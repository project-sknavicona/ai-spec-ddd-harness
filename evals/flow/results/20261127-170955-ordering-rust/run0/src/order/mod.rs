//! 注文コンテキスト。クーポンの割引と、明細ごとの税込み額の計算を持つ。
//!
//! 税込み額 = 単価 × 数量 × (1 − 割引率 ÷ 100) × 1.1 を、明細ごとに
//! 10 進の正確な計算（整数だけ）で四捨五入（0.5 は切り上げ）して合計する。

#[cfg(test)]
mod tests {
    use super::*;

    fn line(price: i64, qty: i64) -> OrderLine {
        OrderLine::new(price, qty).unwrap()
    }

    fn total(lines: Vec<OrderLine>, percent: i64) -> i64 {
        Order::new(lines, DiscountPercent::new(percent).unwrap())
            .tax_inclusive_total()
            .yen()
    }

    // AC-0001-01
    #[test]
    fn ac_0001_01_discount_10_percent() {
        assert_eq!(total(vec![line(1000, 1)], 10), 990);
    }

    // AC-0001-02
    #[test]
    fn ac_0001_02_no_coupon() {
        assert_eq!(total(vec![line(1000, 1)], 0), 1100);
        assert_eq!(DiscountPercent::none().value(), 0);
    }

    // AC-0001-03
    #[test]
    fn ac_0001_03_round_per_line_not_per_total() {
        assert_eq!(total(vec![line(5, 1), line(5, 1)], 0), 12);
    }

    // AC-0001-04
    #[test]
    fn ac_0001_04_discount_100_percent() {
        assert_eq!(total(vec![line(1000, 3)], 100), 0);
    }

    // AC-0001-05
    #[test]
    fn ac_0001_05_rounds_down_below_half() {
        assert_eq!(total(vec![line(999, 1)], 10), 989);
    }

    // AC-0001-09
    #[test]
    fn ac_0001_09_half_rounds_up_with_discount() {
        assert_eq!(total(vec![line(50, 1)], 10), 50);
    }

    // AC-0001-10
    #[test]
    fn ac_0001_10_two_lines_with_discount() {
        assert_eq!(total(vec![line(50, 1), line(50, 1)], 10), 100);
    }

    // AC-0001-11
    #[test]
    fn ac_0001_11_quantity_with_fraction() {
        assert_eq!(total(vec![line(5, 3)], 0), 17);
    }

    // AC-0001-13
    #[test]
    fn ac_0001_13_negative_price_is_rejected() {
        assert!(OrderLine::new(-1, 1).is_err());
        assert!(OrderLine::new(0, 1).is_ok());
    }

    // AC-0001-14
    #[test]
    fn ac_0001_14_quantity_below_one_is_rejected() {
        assert!(OrderLine::new(1000, 0).is_err());
        assert!(OrderLine::new(1000, -1).is_err());
        assert!(OrderLine::new(1000, 1).is_ok());
    }

    // AC-0001-12
    #[test]
    fn ac_0001_12_out_of_range_percent_is_rejected() {
        assert!(DiscountPercent::new(101).is_err());
        assert!(DiscountPercent::new(-1).is_err());
        assert!(DiscountPercent::new(100).is_ok());
        assert!(DiscountPercent::new(0).is_ok());
    }
}

/// 金額（円、整数）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money(i64);

impl Money {
    pub fn yen(self) -> i64 {
        self.0
    }
}

/// 割引率（整数の %、0〜100）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscountPercent(i64);

/// 割引率が 0〜100 の範囲に無い。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidDiscountPercent(pub i64);

impl DiscountPercent {
    pub fn new(percent: i64) -> Result<Self, InvalidDiscountPercent> {
        if (0..=100).contains(&percent) {
            Ok(Self(percent))
        } else {
            Err(InvalidDiscountPercent(percent))
        }
    }

    /// クーポンが無いときは割引率 0 と同じ。
    pub fn none() -> Self {
        Self(0)
    }

    pub fn value(self) -> i64 {
        self.0
    }
}

/// 明細。price は税抜の単価（円）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderLine {
    price: i64,
    qty: i64,
}

/// 単価が 0 未満、または数量が 1 未満の明細。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidLine {
    pub price: i64,
    pub qty: i64,
}

impl OrderLine {
    /// 単価は 0 以上、数量は 1 以上の整数でなければ拒否する。
    pub fn new(price: i64, qty: i64) -> Result<Self, InvalidLine> {
        if price >= 0 && qty >= 1 {
            Ok(Self { price, qty })
        } else {
            Err(InvalidLine { price, qty })
        }
    }
}

impl OrderLine {
    /// 単価 × 数量 × (100 − 割引率) × 11 ÷ 1000 を、整数だけで四捨五入（半分は切り上げ）する。
    fn tax_inclusive(&self, discount: DiscountPercent) -> i64 {
        let scaled = self.price as i128 * self.qty as i128 * (100 - discount.value()) as i128 * 11;
        ((scaled + 500).div_euclid(1000)) as i64
    }
}

/// 注文（集約の根）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    lines: Vec<OrderLine>,
    discount: DiscountPercent,
}

impl Order {
    pub fn new(lines: Vec<OrderLine>, discount: DiscountPercent) -> Self {
        Self { lines, discount }
    }

    /// 明細ごとに四捨五入した税込み額の合計。
    pub fn tax_inclusive_total(&self) -> Money {
        Money(self.lines.iter().map(|l| l.tax_inclusive(self.discount)).sum())
    }
}

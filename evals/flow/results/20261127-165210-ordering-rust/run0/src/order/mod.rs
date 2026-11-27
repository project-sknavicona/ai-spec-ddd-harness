//! 注文：明細ごとに割引・税・四捨五入を行い、確定した税込み額を決める。

/// 金額（円）。注文では、明細ごとに四捨五入した税込み額の合計。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money(pub i64);

/// 注文の明細。price は税抜きの単価（円）。
#[derive(Debug, Clone, Copy)]
pub struct OrderLine {
    pub price: i64,
    pub qty: i64,
}

/// 注文。確定すると、明細と税込み額は変えられない（INV-0001）。
#[derive(Debug, Clone)]
pub struct Order {
    lines: Vec<OrderLine>,
    discount_percent: i64,
    confirmed: Option<Money>,
}

impl Order {
    /// 割引率は 0 以上 100 以下の整数（INV-0003）。範囲外は呼び出し側の誤りとして扱う。
    pub fn new(lines: Vec<OrderLine>, discount_percent: i64) -> Self {
        assert!(
            (0..=100).contains(&discount_percent),
            "割引率は 0 以上 100 以下"
        );
        Order {
            lines,
            discount_percent,
            confirmed: None,
        }
    }

    /// 明細の税込み額（INV-0002）。
    /// 「単価 × 数量 × (1 − 割引率) × 1.1」を整数で厳密に計算し、四捨五入（half_up）する。
    /// 割引は税の前に合成し（POL-0001）、丸めは税を掛けた後の 1 回だけ。
    pub fn line_amount(line: &OrderLine, discount_percent: i64) -> Money {
        // 単価 × 数量 × (100 − 割引率) × 11 を 1000 で割る（= ×(1−率/100)×1.1）
        let scaled = line.price * line.qty * (100 - discount_percent) * 11;
        Money((scaled + 500) / 1000)
    }

    /// 確定する。明細ごとに丸めた税込み額の合計を、注文の税込み額とする（OrderConfirmed の amount）。
    pub fn confirm(&mut self) -> Money {
        if let Some(m) = self.confirmed {
            return m;
        }
        let total = self
            .lines
            .iter()
            .map(|l| Self::line_amount(l, self.discount_percent).0)
            .sum();
        let m = Money(total);
        self.confirmed = Some(m);
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn confirm(lines: &[(i64, i64)], d: i64) -> i64 {
        let lines = lines
            .iter()
            .map(|&(price, qty)| OrderLine { price, qty })
            .collect();
        Order::new(lines, d).confirm().0
    }

    // AC-0001-01
    #[test]
    fn ac_0001_01_no_coupon_1000_is_1100() {
        assert_eq!(confirm(&[(1000, 1)], 0), 1100);
    }

    // AC-0001-02
    #[test]
    fn ac_0001_02_half_rounds_up_per_line() {
        assert_eq!(confirm(&[(5, 1), (5, 1)], 0), 12);
    }

    // AC-0001-03
    #[test]
    fn ac_0001_03_round_per_line_not_per_total() {
        assert_eq!(confirm(&[(4, 1), (4, 1)], 0), 8);
    }

    // AC-0001-04
    #[test]
    fn ac_0001_04_ten_percent_coupon() {
        assert_eq!(confirm(&[(1000, 1)], 10), 990);
    }

    // AC-0001-05
    #[test]
    fn ac_0001_05_discount_before_tax_multi_lines() {
        assert_eq!(confirm(&[(101, 1), (202, 2)], 15), 472);
        assert_eq!(Order::line_amount(&OrderLine { price: 101, qty: 1 }, 15), Money(94));
        assert_eq!(Order::line_amount(&OrderLine { price: 202, qty: 2 }, 15), Money(378));
    }

    // AC-0001-06
    #[test]
    fn ac_0001_06_full_discount_is_zero() {
        assert_eq!(confirm(&[(1000, 3)], 100), 0);
    }

    // AC-0001-10
    #[test]
    fn ac_0001_10_exact_half_after_discount_rounds_up() {
        assert_eq!(confirm(&[(50, 1)], 10), 50);
    }

    // INV-0001：確定後は税込み額が変わらない
    #[test]
    fn confirmed_amount_is_stable() {
        let mut o = Order::new(vec![OrderLine { price: 4, qty: 1 }], 0);
        let a = o.confirm();
        assert_eq!(o.confirm(), a);
    }
}

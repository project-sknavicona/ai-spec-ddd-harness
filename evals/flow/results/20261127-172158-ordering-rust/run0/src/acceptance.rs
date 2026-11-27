//! 受け入れの確認用の薄い入口。注文・決済・精算を順に呼ぶだけ。

use crate::{order, payment, settlement};

/// 明細。price は税抜きの単価（円）、qty は数量。
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub price: i64,
    pub qty: i64,
}

/// 明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
/// (注文の税込み額, 決済の承認額, 精算額) を返す。
pub fn settle(lines: &[Line], discount_percent: i64) -> (i64, i64, i64) {
    let lines = lines.iter().map(|l| order::Line { price: l.price, qty: l.qty }).collect();
    let mut order = order::Order::new(lines, discount_percent);
    order.confirm();
    let total = order.total();
    let authorization = payment::Authorization::approve(1, total);
    let settlement = settlement::Settlement::settle(1, authorization.amount());
    (total, authorization.amount(), settlement.amount())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(items: &[(i64, i64)]) -> Vec<Line> {
        items.iter().map(|&(price, qty)| Line { price, qty }).collect()
    }

    // AC-0001-08
    #[test]
    fn ac_0001_08_payment_does_not_recompute() {
        assert_eq!(settle(&lines(&[(95, 1), (95, 1)]), 0).1, 210);
    }

    // AC-0001-09
    #[test]
    fn ac_0001_09_payment_with_coupon() {
        assert_eq!(settle(&lines(&[(95, 1), (95, 1)]), 10).1, 188);
    }

    // AC-0001-10
    #[test]
    fn ac_0001_10_settlement_equals_approval() {
        assert_eq!(settle(&lines(&[(95, 1), (95, 1)]), 0), (210, 210, 210));
    }

    // AC-0001-11
    #[test]
    fn ac_0001_11_settlement_with_coupon() {
        assert_eq!(settle(&lines(&[(1000, 1)]), 10), (990, 990, 990));
    }

    #[test]
    #[should_panic]
    fn settle_rejects_empty_lines() {
        settle(&[], 0);
    }

    #[test]
    #[should_panic]
    fn settle_rejects_percent_101() {
        settle(&lines(&[(1000, 1)]), 101);
    }
}

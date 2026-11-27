//! 受け入れ確認のための薄い入口。注文・決済・精算を順に呼ぶだけで、業務の規則は持たない。

use crate::order::{DiscountPercent, Order, OrderLine};
use crate::payment::{self, Payment};
use crate::settlement::{self, Settlement};

/// 明細。price は税抜きの単価（円）、qty は数量。
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub price: i64,
    pub qty: i64,
}

/// 明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
/// (注文の税込み額, 決済の承認額, 精算額) を返す。
///
/// 割引率が 0〜100 の範囲外、または単価が 0 未満・数量が 1 未満の明細があるとき、
/// 注文は拒否される（panic する）。
pub fn settle(lines: &[Line], discount_percent: i64) -> (i64, i64, i64) {
    let discount = DiscountPercent::new(discount_percent)
        .unwrap_or_else(|e| panic!("注文は拒否されました：割引率が範囲外です（{}）", e.0));
    let order = Order::new(
        lines
            .iter()
            .map(|l| {
                OrderLine::new(l.price, l.qty).unwrap_or_else(|e| {
                    panic!("注文は拒否されました：明細が不正です（単価 {}、数量 {}）", e.price, e.qty)
                })
            })
            .collect(),
        discount,
    );
    let order_total = order.tax_inclusive_total().yen();
    let payment = Payment::authorize(payment::Money::yen(order_total));
    let settlement = Settlement::settle(settlement::Money::yen(payment.approved().value()));
    (order_total, payment.approved().value(), settlement.amount().value())
}

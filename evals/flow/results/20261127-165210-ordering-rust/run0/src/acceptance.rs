//! 受け入れの確認用の薄い入口。注文・決済・精算の各コンテキストを呼び出して結果を返すだけ。

use crate::order::{Order, OrderLine};
use crate::payment::Payment;
use crate::settlement::Settlement;

/// 明細。price は税抜きの単価（円）、qty は数量。
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub price: i64,
    pub qty: i64,
}

/// 明細と、クーポンの割引率（パーセント。クーポンが無ければ 0）から、
/// (注文の税込み額, 決済の承認額, 精算額) を返す。
pub fn settle(lines: &[Line], discount_percent: i64) -> (i64, i64, i64) {
    let order_lines = lines
        .iter()
        .map(|l| OrderLine {
            price: l.price,
            qty: l.qty,
        })
        .collect();
    let ordered = Order::new(order_lines, discount_percent).confirm().0;
    let authorized = Payment::requested(ordered).authorize().0;
    let settled = Settlement::settle(authorized).amount().0;
    (ordered, authorized, settled)
}

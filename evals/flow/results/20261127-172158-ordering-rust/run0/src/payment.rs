//! 決済：承認額は、注文の税込み額をそのまま受け取る（計算し直さない）。

/// 金額（整数の円）。決済では、注文の金額をそのまま受け取る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money(pub i64);

#[derive(Debug, Clone, Copy)]
pub struct Authorization {
    order_id: u64,
    amount: Money,
}

impl Authorization {
    /// 注文の税込み額（整数の円）をそのまま承認額にする。
    pub fn approve(order_id: u64, order_amount: i64) -> Authorization {
        Authorization { order_id, amount: Money(order_amount) }
    }

    pub fn order_id(&self) -> u64 {
        self.order_id
    }

    pub fn amount(&self) -> i64 {
        self.amount.0
    }
}

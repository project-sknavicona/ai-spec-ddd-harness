//! 精算：精算額は、決済の承認額をそのまま受け取る。

/// 金額（整数の円）。精算では、決済の承認額をそのまま受け取る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money(pub i64);

#[derive(Debug, Clone, Copy)]
pub struct Settlement {
    authorization_id: u64,
    amount: Money,
}

impl Settlement {
    /// 承認額（整数の円）をそのまま精算額にする。合計の 1 円未満の切り捨ては、整数の円には何も変えない。
    pub fn settle(authorization_id: u64, approved_amount: i64) -> Settlement {
        Settlement { authorization_id, amount: Money(approved_amount) }
    }

    pub fn authorization_id(&self) -> u64 {
        self.authorization_id
    }

    pub fn amount(&self) -> i64 {
        self.amount.0
    }
}

//! 精算コンテキスト。承認額を、会計システムの決まりで計上する額にする。

#[cfg(test)]
mod tests {
    use super::*;

    // AC-0001-07
    #[test]
    fn ac_0001_07_settled_equals_approved() {
        assert_eq!(Settlement::settle(Money::yen(990)).amount().value(), 990);
    }
}

/// 金額（円、整数）。精算額。合計の 1 円未満は切り捨てる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money(i64);

impl Money {
    pub fn yen(yen: i64) -> Self {
        Self(yen)
    }

    pub fn value(self) -> i64 {
        self.0
    }
}

/// 精算（集約の根）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settlement {
    amount: Money,
}

impl Settlement {
    /// 承認額（整数の円）を計上する。1 円未満の切り捨ては、整数では何も変えない。
    /// 承認額が整数でなくなる変更が入るときは、ここで切り捨てを入れること（INV-0004）。
    pub fn settle(approved: Money) -> Self {
        Self { amount: approved }
    }

    pub fn amount(&self) -> Money {
        self.amount
    }
}

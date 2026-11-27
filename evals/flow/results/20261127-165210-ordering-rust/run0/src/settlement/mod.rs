//! 精算：承認額の 1 円未満を切り捨てた額を精算額とする。手数料は引かない。

/// 金額（円）。精算では、会計システムに計上する額。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money(pub i64);

/// 精算。
#[derive(Debug, Clone, Copy)]
pub struct Settlement {
    amount: Money,
}

impl Settlement {
    /// 承認額は円単位の整数なので、1 円未満の切り捨て（floor）は今は値を変えない（INV-0005）。
    pub fn settle(authorized_amount: i64) -> Self {
        Settlement {
            amount: Money(authorized_amount),
        }
    }

    /// 精算額（Settled の amount）。
    pub fn amount(&self) -> Money {
        self.amount
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // AC-0001-08
    #[test]
    fn ac_0001_08_no_fee_deducted() {
        assert_eq!(Settlement::settle(999).amount(), Money(999));
    }

    // AC-0001-09
    #[test]
    fn ac_0001_09_floor_does_not_change_integer_amount() {
        assert_eq!(Settlement::settle(8).amount(), Money(8));
    }
}

//! 決済コンテキスト。決済代行に渡す承認額（税込みの合計 1 つ）を持つ。

#[cfg(test)]
mod tests {
    use super::*;

    // AC-0001-06
    #[test]
    fn ac_0001_06_approved_amount_is_the_order_total() {
        // 注文の税込み額の合計 12 円（5 円の明細 2 件）。丸め直して 11 円にはしない。
        assert_eq!(Payment::authorize(Money::yen(12)).approved().value(), 12);
    }
}

/// 金額（円、整数）。承認額。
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

/// 決済（集約の根）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Payment {
    approved: Money,
}

impl Payment {
    /// 注文が丸めた整数の合計をそのまま承認額にする（決済側で丸め直しても変わらない）。
    pub fn authorize(order_total: Money) -> Self {
        Self { approved: order_total }
    }

    pub fn approved(&self) -> Money {
        self.approved
    }
}

//! 決済：注文が確定した税込み額を、そのまま承認額とする。

/// 金額（円）。決済では、注文が確定した合計をそのまま受け取った額。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money(pub i64);

/// 決済。承認を求める額は、受け取った OrderConfirmed の amount のまま保持する（INV-0004）。
#[derive(Debug, Clone, Copy)]
pub struct Payment {
    amount: Money,
}

impl Payment {
    /// 注文が確定した合計を受け取る（丸め前の明細から計算し直さない）。
    pub fn requested(order_confirmed_amount: i64) -> Self {
        Payment {
            amount: Money(order_confirmed_amount),
        }
    }

    /// 承認する。承認額は受け取った額と同額（PaymentAuthorized の amount）。
    pub fn authorize(&self) -> Money {
        self.amount
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // AC-0001-07
    #[test]
    fn ac_0001_07_authorized_amount_is_received_total_not_recomputed() {
        // 4 円の明細 2 件：注文の確定額は 8 円（丸め前の 8.8 円から計算し直した 9 円ではない）
        assert_eq!(Payment::requested(8).authorize(), Money(8));
    }
}

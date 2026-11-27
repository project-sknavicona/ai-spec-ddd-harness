// ドメイン層が、インフラ層と、関係の無い別のコンテキストを使っている
use crate::ordering::infrastructure::OrderDao;
use super::super::billing::Invoice;

/// 注文。use crate::billing::Ledger; のようにコメントに書いた use は読まない。
pub struct Order {
    pub confirmed: bool,
}

impl Order {
    pub fn confirm(&mut self, dao: &OrderDao) -> Invoice {
        let s = "crate::billing::Nothing は文字列の中なので依存にしない";
        let _ = s;
        self.confirmed = true;
        dao.save();
        Invoice { amount: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ac_0001_01_confirms() {
        let mut o = Order { confirmed: false };
        o.confirm(&OrderDao);
        assert!(o.confirmed);
    }
}

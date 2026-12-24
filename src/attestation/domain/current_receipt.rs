//! 今のコミットの受領証の状態。判定の入力（ADR-0003 の「受領証」）と、資料の表示に渡す値。

use super::carry_over::{FoundReceipt, NoReceipt};
use super::receipt::{Receipt, affects_tests};

/// 受領証が、承認と照合に使えるか。
#[derive(Debug, Clone, PartialEq)]
pub enum ReceiptState {
    /// 使える
    Usable(FoundReceipt),
    /// コミットしていない変更がある状態で作られたので、使えない
    Dirty(FoundReceipt),
    /// 見つからない
    Missing(NoReceipt),
}

impl ReceiptState {
    pub fn of(found: Result<FoundReceipt, NoReceipt>) -> ReceiptState {
        match found {
            Ok(found) if found.receipt.dirty => ReceiptState::Dirty(found),
            Ok(found) => ReceiptState::Usable(found),
            Err(reason) => ReceiptState::Missing(reason),
        }
    }
}

/// 今のコミットの受領証について、後のコンテキストが受け取る値。
#[derive(Debug, Clone, PartialEq)]
pub struct CurrentReceipt {
    pub state: ReceiptState,
    /// コミットしていない変更のあるファイルのうち、仕様・sdh の記録・デモを除いたもの。
    /// 空でなければ、受領証の結果は、今のコードのものとは限らない
    pub uncommitted: Vec<String>,
}

impl CurrentReceipt {
    /// uncommitted は、コミットしていない変更のあるすべてのファイル。
    pub fn new(found: Result<FoundReceipt, NoReceipt>, uncommitted: Vec<String>) -> CurrentReceipt {
        let mut code = affects_tests(uncommitted);
        code.retain(|path| !path.starts_with("spec/") && !path.starts_with(".sdh/"));
        CurrentReceipt { state: ReceiptState::of(found), uncommitted: code }
    }

    /// 見つかった受領証とそのコミット。使えないものも返す。
    pub fn found(&self) -> Option<&FoundReceipt> {
        match &self.state {
            ReceiptState::Usable(found) | ReceiptState::Dirty(found) => Some(found),
            ReceiptState::Missing(_) => None,
        }
    }

    pub fn receipt(&self) -> Option<&Receipt> {
        self.found().map(|found| &found.receipt)
    }

    /// 見つからない理由。
    pub fn missing(&self) -> Option<NoReceipt> {
        match self.state {
            ReceiptState::Missing(reason) => Some(reason),
            _ => None,
        }
    }
}

//! 受領証のテストの一部を再実行し、受領証と同じ結果になるかを照合する。

use std::path::Path;

use super::receipts::find_receipt;
use crate::attestation::domain::carry_over::{FoundReceipt, NoReceipt};
use crate::attestation::domain::current_receipt::ReceiptState;
use crate::attestation::domain::rerun_filter::{Mismatch, mismatches, rerun_command, rerun_outcomes, rerunnable_tests};
use crate::attestation::domain::same_pick::pick;
use crate::attestation::infrastructure::test_command;

/// 照合の結果。
#[derive(Debug, Clone, PartialEq)]
pub enum Recheck {
    /// 受領証が無い
    NoReceipt(NoReceipt),
    /// コミットしていない変更がある状態で作られた受領証
    Dirty,
    /// 再実行できるテストの結果が無い
    NoTests,
    /// go test でも cargo test でもないコマンド
    OtherCommand(Vec<String>),
    /// 結果が違うテストがある
    Different(Vec<Mismatch>),
    /// commit の受領証の、再実行できる total 件のうち rerun 件を再実行し、すべて一致した
    Same { commit: String, total: usize, rerun: usize },
}

/// 今のコミットの受領証から count 件を選んで再実行する。on_stderr には、コマンドの標準エラーを渡す。
pub fn recheck(root: &Path, count: usize, on_stderr: &mut dyn FnMut(&[u8])) -> Recheck {
    let FoundReceipt { receipt, commit } = match ReceiptState::of(find_receipt(root)) {
        ReceiptState::Usable(found) => found,
        ReceiptState::Dirty(_) => return Recheck::Dirty,
        ReceiptState::Missing(reason) => return Recheck::NoReceipt(reason),
    };
    let tests = rerunnable_tests(&receipt);
    if tests.is_empty() {
        return Recheck::NoTests;
    }
    let picked = pick(&tests, &commit, count);
    let Some(command) = rerun_command(&receipt.command, &picked) else {
        return Recheck::OtherCommand(receipt.command);
    };
    // 失敗したテストがあると終了コードは 0 にならないので、出力の結果だけで照合する。実行できなければ、結果は無いものとする
    let output = test_command::run(root, &command).unwrap_or_default();
    on_stderr(&output.stderr);
    match mismatches(&receipt, &picked, &rerun_outcomes(&command, &output.stdout)) {
        different if different.is_empty() => Recheck::Same { commit, total: tests.len(), rerun: picked.len() },
        different => Recheck::Different(different),
    }
}

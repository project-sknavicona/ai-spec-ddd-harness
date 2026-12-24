//! 案件にある受領証を探す。

use std::path::Path;

use crate::attestation::domain::acceptance_id::AcceptanceId;
use crate::attestation::domain::carry_over::{self, FoundReceipt, NoReceipt};
use crate::attestation::domain::current_receipt::CurrentReceipt;
use crate::attestation::domain::receipt::Receipt;
use crate::attestation::infrastructure::receipt_files;
use crate::foundation::infrastructure::git;
use crate::specification::domain::spec::Spec;

/// 今のコミットの受領証。無ければ、記録とデモだけを変えたコミットをさかのぼって探す。
pub fn find_receipt(root: &Path) -> Result<FoundReceipt, NoReceipt> {
    carry_over::find_receipt(&git::runner(root), &|commit| receipt_files::load(root, commit))
}

/// 今のコミットの受領証の状態と、コミットしていないファイル。
pub fn current_receipt(root: &Path) -> CurrentReceipt {
    CurrentReceipt::new(find_receipt(root), git::uncommitted(root))
}

/// 日時が最も新しい受領証。今のコミットのものとは限らないので、資料に示すためだけに使う。
pub fn latest_receipt(root: &Path) -> Option<Receipt> {
    receipt_files::load_all(root).into_iter().max_by(|a, b| a.at.cmp(&b.at))
}

/// 仕様のすべての受入基準の ID。機能仕様の順に並べる。
pub fn acceptance_ids(spec: &Spec) -> Vec<AcceptanceId> {
    spec.features.iter().flat_map(|feature| &feature.value.acceptance).map(|a| AcceptanceId::new(&a.id)).collect()
}

//! 方針 ReceiptCarryOver（POL-0401-CARRY-OVER）：今のコミットの受領証を、記録とデモだけを変えたコミットをさかのぼって探す。

use std::fmt;

use super::receipt::Receipt;
use crate::foundation::domain::git::{GitCommand, prefix, under};
use crate::specification::domain::record_place::keeps_receipt;

/// 調べるコミットの数の上限。今のコミットを含む。
const SEARCHED_COMMITS: usize = 20;

/// 受領証と、それがあったコミット。
#[derive(Debug, Clone, PartialEq)]
pub struct FoundReceipt {
    pub receipt: Receipt,
    pub commit: String,
}

/// 今のコミットの受領証が無い理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoReceipt {
    /// コミットが 1 つも無い
    NoCommit,
    /// さかのぼれる範囲に受領証が無い
    NotFound,
}

impl fmt::Display for NoReceipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            NoReceipt::NoCommit => "git のコミットが無い",
            NoReceipt::NotFound => "今のコミットのテストの受領証が無い（sdh attest で作り、コミットする）",
        })
    }
}

/// 今のコミットから近い順に探す。read は、コミットの受領証を読む関数で、無いか読めなければ None を返す。
/// マージのコミットでは、違いが引き継げるファイルだけになる親を、すべてたどる。
pub fn find_receipt(git: &GitCommand, read: &dyn Fn(&str) -> Option<Receipt>) -> Result<FoundReceipt, NoReceipt> {
    let head = git(&["rev-parse", "HEAD"]).unwrap_or_default().trim().to_string();
    if head.is_empty() {
        return Err(NoReceipt::NoCommit);
    }
    let folder = prefix(git);
    let mut commits = vec![head];
    for at in 0..SEARCHED_COMMITS {
        let Some(commit) = commits.get(at).cloned() else { break };
        if let Some(receipt) = read(&commit) {
            return Ok(FoundReceipt { receipt, commit });
        }
        for parent in git(&["rev-parse", &format!("{commit}^@")]).unwrap_or_default().split_whitespace() {
            if !commits.iter().any(|known| known == parent) && only_records_changed(git, &folder, parent, &commit) {
                commits.push(parent.to_string());
            }
        }
    }
    Err(NoReceipt::NotFound)
}

/// 2 つのコミットの違いが、受領証を引き継げるファイルだけか。folder は、リポジトリの最上位から見た案件のフォルダー。
/// 案件の外のファイルの違いは、引き継げないものとみなす。
fn only_records_changed(git: &GitCommand, folder: &str, parent: &str, commit: &str) -> bool {
    // -z は、日本語のパスを引用符で囲まずに受け取るため。--no-renames は、コードを記録の場所へ移したときに、元のパスも受け取るため
    let changed = git(&["diff", "--name-only", "--no-renames", "-z", parent, commit]);
    changed.is_ok_and(|paths| paths.split('\0').filter(|p| !p.is_empty()).all(|p| under(folder, p).is_some_and(keeps_receipt)))
}

//! 受領証のファイル（.sdh/attest/<コミット>.json）。

use std::path::Path;

use crate::attestation::domain::receipt::{Receipt, path_of};
use crate::attestation::domain::receipt_json;
use crate::foundation::infrastructure::files;

/// 保存し、案件のルートからの相対パスを返す。同じコミットの受領証があれば上書きする。
pub fn save(root: &Path, receipt: &Receipt) -> Result<String, String> {
    let path = receipt.path();
    files::write(&files::join(root, &path), receipt_json::write(receipt)).map_err(|e| e.to_string())?;
    Ok(path)
}

/// コミットの受領証を読む。無いか、受領証として読めなければ None。
pub fn load(root: &Path, commit: &str) -> Option<Receipt> {
    read(root, &path_of(commit))
}

/// 読める受領証をすべて、ファイル名の順に返す。
pub fn load_all(root: &Path) -> Vec<Receipt> {
    files::glob(root, &path_of("*")).iter().filter_map(|path| read(root, path)).collect()
}

fn read(root: &Path, path: &str) -> Option<Receipt> {
    let content = std::fs::read(files::join(root, path)).ok()?;
    receipt_json::read(&String::from_utf8_lossy(&content)).ok()
}

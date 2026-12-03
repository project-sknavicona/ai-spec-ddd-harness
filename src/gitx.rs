//! git の実行ファイルを呼ぶ小さな補助。git が無い環境では、呼び出し元が「確かめられない」と扱う。

use std::path::Path;
use std::process::Command;

/// root で git を実行し、標準出力（末尾の改行を除く）を返す。
pub fn run(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").arg("-C").arg(root).args(args).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string())
}

/// git の設定の user.email。
pub fn user_email(root: &Path) -> String {
    run(root, &["config", "user.email"]).unwrap_or_default().trim().to_string()
}

/// ファイルを最後に変えたコミットの作者のメールアドレス。
pub fn last_author(root: &Path, file: &str) -> String {
    run(root, &["log", "-1", "--format=%ae", "--", file]).unwrap_or_default().trim().to_string()
}

/// ファイルに、コミットしていない変更があるか。
pub fn dirty(root: &Path, file: &str) -> bool {
    run(root, &["status", "--porcelain", "--", file]).is_ok_and(|s| !s.trim().is_empty())
}

/// 今のコミットの ID。
pub fn head(root: &Path) -> String {
    run(root, &["rev-parse", "HEAD"]).unwrap_or_default().trim().to_string()
}

/// ブロブ ID の中身を git から取り出す。
pub fn show(root: &Path, blob: &str) -> Option<String> {
    run(root, &["cat-file", "-p", blob]).ok()
}

/// 基点（コミット・枝・タグ）を、コミットの ID にする。
pub fn rev_parse(root: &Path, r#ref: &str) -> Result<String, String> {
    run(root, &["rev-parse", "--verify", &format!("{ref}^{{commit}}")]).map(|s| s.trim().to_string()).map_err(|e| format!("基点 {ref} がありません: {e}"))
}

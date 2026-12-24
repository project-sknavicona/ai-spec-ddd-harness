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

/// git のリポジトリの最上位から root までのパス（"proj/" の形。root が最上位なら空）。
/// git log・diff・status が返すパスは最上位からなので、root からのパスとして使う前に、必ず under で直す。
pub fn prefix(git: &dyn Fn(&[&str]) -> Result<String, String>) -> String {
    git(&["rev-parse", "--show-prefix"]).unwrap_or_default().trim_end_matches(['\n', '\r']).to_string()
}

/// 最上位からのパスを、root からのパスにする。root の外なら None。
pub fn under<'a>(prefix: &str, path: &'a str) -> Option<&'a str> {
    path.strip_prefix(prefix)
}

/// コミットしていない変更のあるファイル（git に入れていない新しいファイルを含み、.gitignore で外したものは含まない）。
/// root からのパスで返す。root の外のものは「（リポジトリの）<最上位からのパス>」。
pub fn uncommitted(root: &Path) -> Vec<String> {
    // -z：日本語のパスも引用符で囲まずに受け取る。all：新しいフォルダーも、フォルダーごとではなくファイルごとに受け取る
    let st = run(root, &["status", "--porcelain", "-z", "--untracked-files=all"]).unwrap_or_default();
    let pre = prefix(&|a: &[&str]| run(root, a));
    let mut out = vec![];
    let mut add = |p: &str| out.push(under(&pre, p).map_or_else(|| format!("（リポジトリの）{p}"), str::to_string));
    let mut it = st.split('\0').filter(|x| !x.is_empty());
    while let Some(e) = it.next() {
        let (code, p) = (e.get(..2).unwrap_or(""), e.get(3..).unwrap_or(""));
        add(p);
        // 名前を変えたものは、次の項目が元の名前
        if (code.contains('R') || code.contains('C')) && let Some(old) = it.next() {
            add(old);
        }
    }
    out
}

/// 中身が同じか。改行の違い（CRLF と LF）だけなら同じとみなす（Windows の git は、取り出すときに改行を CRLF にすることがある）。
pub fn same_text(a: &[u8], b: &[u8]) -> bool {
    a == b || lf(a) == lf(b)
}

/// CRLF を LF にする。バイナリ（NUL を含むもの）はそのまま。
pub fn lf(b: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    if !b.windows(2).any(|w| w == b"\r\n") || b.contains(&0) {
        return b.into();
    }
    let mut out = Vec::with_capacity(b.len());
    for (i, &c) in b.iter().enumerate() {
        if !(c == b'\r' && b.get(i + 1) == Some(&b'\n')) {
            out.push(c);
        }
    }
    out.into()
}

/// git が改行を直してから入れる設定（core.autocrlf が true か input）か。設定は動いている間に変わらないので、root ごとに 1 回だけ読む。
pub fn autocrlf(root: &Path) -> bool {
    static CACHE: std::sync::Mutex<std::collections::BTreeMap<std::path::PathBuf, bool>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    if let Some(x) = CACHE.lock().ok().and_then(|c| c.get(root).copied()) {
        return x;
    }
    let v = matches!(run(root, &["config", "core.autocrlf"]).unwrap_or_default().trim(), "true" | "input");
    if let Ok(mut c) = CACHE.lock() {
        c.insert(root.to_path_buf(), v);
    }
    v
}

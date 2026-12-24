//! 基点（git の ref）との比較。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::report::{Comparison, Finding, Interference, Result as Report};

/// 一時フォルダー。落とすと消える。
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(prefix: &str) -> std::io::Result<TempDir> {
        let base = std::env::temp_dir();
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        for i in 0..100u32 {
            let p = base.join(format!("{prefix}{}-{nanos}-{i}", std::process::id()));
            if std::fs::create_dir(&p).is_ok() {
                return Ok(TempDir(p));
            }
        }
        Err(std::io::Error::other("一時フォルダーを作れません"))
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// git の基点（コミット・枝・タグ）の中身を一時フォルダーに取り出す。root がリポジトリの途中のフォルダーなら、そのフォルダーの中だけ。
/// git archive は使わない（.gitattributes の export-ignore を付けたファイルが抜け、基点に無かったことになるため）。
/// 一時の index に読み込んでから書き出すので、手元の index と作業ツリーには触れない。
pub fn snapshot(root: &Path, r#ref: &str) -> Result<TempDir, String> {
    let fail = |e: String| format!("基点 {} を git から取り出せません: {e}", r#ref);
    let tree = crate::gitx::run(root, &["rev-parse", "--verify", &format!("{}:./", r#ref)]).map_err(fail)?;
    let git_dir = crate::gitx::run(root, &["rev-parse", "--absolute-git-dir"]).map_err(fail)?;
    let dir = TempDir::new("sdh-base-").map_err(|e| e.to_string())?;
    let work = TempDir::new("sdh-index-").map_err(|e| e.to_string())?;
    let git = |args: &[&str]| -> Result<(), String> {
        let out = Command::new("git")
            .current_dir(dir.path())
            .env("GIT_DIR", git_dir.trim())
            .env("GIT_WORK_TREE", dir.path())
            .env("GIT_INDEX_FILE", work.path().join("index"))
            .args(args)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() { Ok(()) } else { Err(fail(String::from_utf8_lossy(&out.stderr).trim().to_string())) }
    };
    git(&["read-tree", "--no-sparse-checkout", tree.trim()])?;
    git(&["checkout-index", "--all", "--force", "--quiet"])?;
    Ok(dir)
}

/// 基点と今の指摘を照らし合わせる鍵。行番号は動くので含めず、ファイルだけを使う。
fn finding_key(f: &Finding) -> String {
    let files: Vec<&str> = f
        .trace
        .iter()
        .map(|t| match t.rfind(':') {
            Some(i) if t[i + 1..].trim_start_matches(['-', '+']).starts_with(|c: char| c.is_ascii_digit()) => &t[..i],
            _ => t.as_str(),
        })
        .collect();
    format!("{}\0{}\0{}", f.law, f.message, files.join(","))
}

/// 基点の結果と今の結果を、解消・新規・継続に分け、干渉の候補を求める（03 の「法則どうしの干渉」）。
pub fn compare(base: &Report, cur: &Report) -> Comparison {
    let bk: BTreeMap<String, &Finding> = base.findings.iter().map(|f| (finding_key(f), f)).collect();
    let mut ck = BTreeSet::new();
    let mut c = Comparison::default();
    for f in &cur.findings {
        let k = finding_key(f);
        if bk.contains_key(&k) {
            c.continued.push(f.clone());
        } else {
            c.new.push(f.clone());
        }
        ck.insert(k);
    }
    for f in &base.findings {
        if !ck.contains(&finding_key(f)) {
            c.resolved.push(f.clone());
        }
    }
    // 解消した違反と、新たに生じた別の法則の違反が、同じ観測事実を根拠に含めば、干渉の候補とする。
    for r in &c.resolved {
        let facts: BTreeSet<&String> = r.facts.iter().collect();
        for n in &c.new {
            if n.law == r.law {
                continue;
            }
            let mut shared: Vec<String> = n.facts.iter().filter(|id| facts.contains(id)).cloned().collect();
            if !shared.is_empty() {
                shared.sort();
                c.interference.push(Interference {
                    resolved: format!("{}：{}", r.law, r.message),
                    new: format!("{}：{}", n.law, n.message),
                    shared_facts: shared,
                });
            }
        }
    }
    c
}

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

/// git の基点（コミット・枝・タグ）の中身を一時フォルダーに取り出す。
pub fn snapshot(root: &Path, r#ref: &str) -> Result<TempDir, String> {
    let out = Command::new("git").arg("-C").arg(root).args(["archive", "--format=tar", r#ref]).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("基点 {} を git から取り出せません: {}", r#ref, String::from_utf8_lossy(&out.stderr).trim()));
    }
    let dir = TempDir::new("sdh-base-").map_err(|e| e.to_string())?;
    untar(&out.stdout, dir.path())?;
    Ok(dir)
}

fn octal(b: &[u8]) -> u64 {
    let s: String = b.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
    u64::from_str_radix(s.trim(), 8).unwrap_or(0)
}

fn cstr(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

/// git archive の tar（ustar と pax の拡張ヘッダー）を展開する。
fn untar(data: &[u8], dir: &Path) -> Result<(), String> {
    let mut i = 0;
    let mut long_name: Option<String> = None;
    while i + 512 <= data.len() {
        let h = &data[i..i + 512];
        if h.iter().all(|&c| c == 0) {
            break;
        }
        let size = octal(&h[124..136]) as usize;
        let typeflag = h[156];
        let body_start = i + 512;
        let body_end = body_start + size;
        if body_end > data.len() {
            return Err("tar が途中で切れています".into());
        }
        let body = &data[body_start..body_end];
        i = body_start + size.div_ceil(512) * 512;
        match typeflag {
            b'x' => {
                // pax の拡張ヘッダー："<長さ> path=<名前>\n" の並び
                let text = String::from_utf8_lossy(body);
                for rec in text.split('\n') {
                    if let Some((_, kv)) = rec.split_once(' ')
                        && let Some(p) = kv.strip_prefix("path=")
                    {
                        long_name = Some(p.to_string());
                    }
                }
                continue;
            }
            b'g' => continue,
            _ => {}
        }
        let name = long_name.take().unwrap_or_else(|| {
            let prefix = cstr(&h[345..500]);
            let n = cstr(&h[0..100]);
            if prefix.is_empty() { n } else { format!("{prefix}/{n}") }
        });
        let parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        if parts.contains(&"..") || name.starts_with('/') {
            continue;
        }
        let mut p = dir.to_path_buf();
        for part in &parts {
            p.push(part);
        }
        match typeflag {
            b'5' => {
                let _ = std::fs::create_dir_all(&p);
            }
            b'0' | 0 => {
                if let Some(parent) = p.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                std::fs::write(&p, body).map_err(|e| e.to_string())?;
            }
            _ => {}
        }
    }
    Ok(())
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

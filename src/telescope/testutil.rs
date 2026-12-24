//! 言語ごとの読み取り（コード解析）の単体テストの共通部分。
//! 小さなソースを一時フォルダーに書き、読み取りの結果を、比べやすい 1 行ずつの文字列にする。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{Scope, Unread};
use crate::fact::Fact;
use crate::gojson::Value;
use crate::spec::{CodeContext, FieldCode};

/// 一時フォルダー。捨てるときに消す。
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

static SEQ: AtomicUsize = AtomicUsize::new(0);

/// 空の一時フォルダーを作る。
pub fn temp_dir() -> TempDir {
    let n = SEQ.fetch_add(1, Ordering::SeqCst);
    let p = std::env::temp_dir().join(format!("sdh-telescope-test-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    TempDir(p)
}

/// files（根からの相対パス → 中身）を一時フォルダーに書き、根を返す。
pub fn write(files: &[(&str, &str)]) -> TempDir {
    let bs: Vec<(&str, &[u8])> = files.iter().map(|(p, s)| (*p, s.as_bytes())).collect();
    write_bytes(&bs)
}

/// files（根からの相対パス → バイト列）を一時フォルダーに書き、根を返す。
pub fn write_bytes(files: &[(&str, &[u8])]) -> TempDir {
    let root = temp_dir();
    for (p, b) in files {
        let abs = root.path().join(p);
        std::fs::create_dir_all(abs.parent().unwrap()).unwrap();
        std::fs::write(&abs, b).unwrap();
    }
    root
}

/// include と、コードの場所とコンテキスト・層の対応（"パターン=コンテキスト/層"）から検査範囲を作る。
pub fn scope(root: &Path, include: &[&str], places: &[&str]) -> Scope {
    let mut code = FieldCode { include: include.iter().map(|s| s.to_string()).collect(), ..Default::default() };
    for p in places {
        let (m, cl) = p.split_once('=').unwrap_or((p, ""));
        let (c, l) = cl.split_once('/').unwrap_or((cl, ""));
        code.contexts.push(CodeContext { r#match: m.into(), context: c.into(), layer: l.into() });
    }
    Scope::new(root, Some(&code))
}

/// Go の %v で値を書く。
fn v(x: &Value) -> String {
    match x {
        Value::Null => "<nil>".into(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => crate::gojson::format_float(*f),
        Value::Str(s) => s.clone(),
        Value::Arr(a) => format!("[{}]", a.iter().map(v).collect::<Vec<_>>().join(" ")),
        Value::Obj(kv) => format!("map[{}]", kv.iter().map(|(k, x)| format!("{k}:{}", v(x))).collect::<Vec<_>>().join(" ")),
    }
}

/// 観測事実を「述語 主語 鍵=値 …」の 1 行ずつにして並べる（値は、鍵の名前の順）。
pub fn lines(facts: &[Fact]) -> Vec<String> {
    let mut out: Vec<String> = facts
        .iter()
        .map(|f| {
            let mut kv: Vec<String> = match &f.content.value {
                Value::Obj(m) => m.iter().map(|(k, x)| format!("{k}={}", v(x))).collect(),
                _ => vec![],
            };
            kv.sort();
            format!("{} {} {}", f.predicate, f.subject, kv.join(" ")).trim().to_string()
        })
        .collect();
    out.sort();
    out
}

fn has_all(l: &str, want: &[&str]) -> bool {
    let l = format!(" {l} ");
    want.iter().all(|w| l.contains(&format!(" {w} ")))
}

/// lines の中に、want の語をすべて含む行があるかを確かめる。
#[track_caller]
pub fn has(lines: &[String], want: &[&str]) {
    if !lines.iter().any(|l| has_all(l, want)) {
        panic!("{want:?} をすべて含む行がありません:\n{}", lines.join("\n"));
    }
}

/// lines の中に、want の語をすべて含む行が無いことを確かめる。
#[track_caller]
pub fn none(lines: &[String], want: &[&str]) {
    if let Some(l) = lines.iter().find(|l| has_all(l, want)) {
        panic!("{want:?} をすべて含む行があります：{l}");
    }
}

/// 未観測を「何：理由」の 1 行ずつにする。
pub fn unread(us: &[Unread]) -> Vec<String> {
    let mut out: Vec<String> = us.iter().map(|u| format!("{}：{}", u.what, u.reason)).collect();
    out.sort();
    out
}

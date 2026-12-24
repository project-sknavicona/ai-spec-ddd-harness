//! JUnit の XML（Maven Surefire・Gradle・pytest --junitxml・jest-junit・vitest の junit 出力が共通で使う形）を読む。
//! Go 以外の言語のテスト結果は、この形で受け取る。テストの名前は「クラス名#テスト名」で持つ。

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;
use std::time::SystemTime;

use quick_xml::events::{BytesStart, Event};
use regex::Regex;

use super::TestRef;
use crate::util::{base, ext, glob, join};

#[derive(Default)]
struct Case {
    name: String,
    classname: String,
    failure: bool,
    error: bool,
    skipped: bool,
    /// テストが出力した文（system-out）
    out: String,
}

#[derive(Default)]
struct Suite {
    cases: Vec<Case>,
    suites: Vec<Suite>,
}

enum Frame {
    Suite(Suite),
    Case(Case),
    /// testcase の中の system-out
    Out(String),
    Other,
}

fn local(e: &BytesStart) -> String {
    String::from_utf8_lossy(e.local_name().as_ref()).into_owned()
}

fn attrs(e: &BytesStart) -> Result<(String, String), String> {
    let (mut name, mut classname) = (String::new(), String::new());
    for a in e.attributes() {
        let a = a.map_err(|x| x.to_string())?;
        let k = String::from_utf8_lossy(a.key.local_name().as_ref()).into_owned();
        if k == "name" || k == "classname" {
            let v = a.unescape_value().map_err(|x| x.to_string())?.into_owned();
            if k == "name" {
                name = v;
            } else {
                classname = v;
            }
        }
    }
    Ok((name, classname))
}

/// 開いた要素の枠を作る。親が testsuite（か根）なら testsuite・testcase を、親が testcase なら failure・error・skipped を見る。
fn open(stack: &mut [Frame], e: &BytesStart, is_root: bool) -> Result<Frame, String> {
    if is_root {
        return Ok(Frame::Suite(Suite::default()));
    }
    let name = local(e);
    match stack.last_mut() {
        Some(Frame::Suite(_)) if name == "testsuite" => Ok(Frame::Suite(Suite::default())),
        Some(Frame::Suite(_)) if name == "testcase" => {
            let (n, c) = attrs(e)?;
            Ok(Frame::Case(Case { name: n, classname: c, ..Default::default() }))
        }
        Some(Frame::Case(c)) => {
            match name.as_str() {
                "failure" => c.failure = true,
                "error" => c.error = true,
                "skipped" => c.skipped = true,
                "system-out" => return Ok(Frame::Out(String::new())),
                _ => {}
            }
            Ok(Frame::Other)
        }
        _ => Ok(Frame::Other),
    }
}

fn close(stack: &mut [Frame], f: Frame) {
    match (stack.last_mut(), f) {
        (Some(Frame::Suite(p)), Frame::Suite(s)) => p.suites.push(s),
        (Some(Frame::Suite(p)), Frame::Case(c)) => p.cases.push(c),
        (Some(Frame::Case(c)), Frame::Out(t)) => {
            if !c.out.is_empty() {
                c.out.push('\n');
            }
            c.out.push_str(&t);
        }
        _ => {}
    }
}

fn parse(b: &[u8]) -> Result<Suite, String> {
    let text = String::from_utf8_lossy(b);
    let mut r = quick_xml::Reader::from_str(&text);
    r.config_mut().check_end_names = true;
    let mut stack: Vec<Frame> = vec![];
    let mut root: Option<Suite> = None;
    loop {
        match r.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) => {
                if root.is_some() && stack.is_empty() {
                    break; // 根の後は読まない（Go と同じ）
                }
                let is_root = stack.is_empty();
                let f = open(&mut stack, &e, is_root)?;
                stack.push(f);
            }
            Event::Empty(e) => {
                if root.is_some() && stack.is_empty() {
                    break;
                }
                let is_root = stack.is_empty();
                let f = open(&mut stack, &e, is_root)?;
                if is_root {
                    if let Frame::Suite(s) = f {
                        root = Some(s);
                    }
                } else {
                    close(&mut stack, f);
                }
            }
            Event::End(_) => {
                let f = stack.pop().ok_or("閉じる要素がありません")?;
                if stack.is_empty() {
                    if let Frame::Suite(s) = f {
                        root = Some(s);
                    }
                    break;
                }
                close(&mut stack, f);
            }
            Event::Eof => {
                if !stack.is_empty() {
                    return Err("unexpected EOF".into());
                }
                break;
            }
            // system-out の文字：地の文・CDATA・文字の参照（&lt; など）
            e => {
                let Some(Frame::Out(o)) = stack.last_mut() else { continue };
                match e {
                    Event::Text(t) => o.push_str(&t.decode().map_err(|e| e.to_string())?),
                    Event::CData(t) => o.push_str(&t.decode().map_err(|e| e.to_string())?),
                    Event::GeneralRef(r) => match r.resolve_char_ref() {
                        Ok(Some(c)) => o.push(c),
                        _ => {
                            let name = r.decode().map_err(|e| e.to_string())?;
                            match quick_xml::escape::resolve_predefined_entity(&name) {
                                Some(x) => o.push_str(x),
                                None => o.push_str(&format!("&{name};")),
                            }
                        }
                    },
                    _ => {}
                }
            }
        }
    }
    root.ok_or_else(|| "EOF".to_string())
}

/// JUnit の XML の 1 ファイルから、テストごとの結果を読んで res に足す。
pub fn junit_xml(b: &[u8], res: &mut BTreeMap<String, String>) -> Result<(), String> {
    // 根は <testsuites> か <testsuite>。どちらでも、中の testsuite と testcase をたどる。
    let root = parse(b)?;
    fn walk(s: &Suite, res: &mut BTreeMap<String, String>) {
        for c in &s.cases {
            let st = if c.failure || c.error {
                "fail"
            } else if c.skipped {
                "skip"
            } else {
                "pass"
            };
            let key = format!("{}#{}", c.classname, c.name);
            let st = super::worse(res.get(&key).map_or(st, String::as_str), st).to_string();
            res.insert(key, st);
        }
        for x in &s.suites {
            walk(x, res);
        }
    }
    walk(&root, res);
    Ok(())
}

/// JUnit の XML から、テストごとの出力（testcase の中の system-out）を読む。名前は、合否（junit_xml）と同じ「クラス名#テスト名」。
pub fn evidence_junit(b: &[u8]) -> BTreeMap<String, String> {
    fn walk(s: &Suite, res: &mut BTreeMap<String, String>) {
        for c in s.cases.iter().filter(|c| !c.out.trim().is_empty()) {
            let e = res.entry(format!("{}#{}", c.classname, c.name)).or_default();
            if !e.is_empty() {
                e.push('\n');
            }
            e.push_str(&c.out);
        }
        for x in &s.suites {
            walk(x, res);
        }
    }
    let mut res = BTreeMap::new();
    if let Ok(root) = parse(b) {
        walk(&root, &mut res);
    }
    res.into_iter().map(|(k, v)| (k, super::quality::cap(&v))).collect()
}

/// パターン（リポジトリの根からの相対。** は使えない。filepath.Glob の形）に合う JUnit の XML を読む。
/// since より前に書かれたファイルは、前の実行の残りなので読まない（古い結果で受領証を作らないため）。
/// 戻り値は、テストごとの結果と、読んだファイル（根からの相対パス）。
pub fn read_junit_files(root: &Path, patterns: &[String], since: SystemTime) -> Result<(BTreeMap<String, String>, Vec<String>), String> {
    let mut res = BTreeMap::new();
    let mut read = vec![];
    for p in patterns {
        // Go の filepath.Join(root, p) と同じく、/ で始まるパターンも根からの相対として扱う
        for m in glob(root, p.trim_start_matches('/')) {
            let abs = join(root, &m);
            let Ok(st) = std::fs::metadata(&abs) else { continue };
            if st.is_dir() || st.modified().is_ok_and(|t| t < since) {
                continue;
            }
            let b = std::fs::read(&abs).map_err(|e| e.to_string())?;
            junit_xml(&b, &mut res).map_err(|e| format!("JUnit の XML を読めません（{}）: {e}", go_join(root, &m)))?;
            read.push(m);
        }
    }
    Ok((res, read))
}

/// Go の filepath.Join(root, rel) の表示（根が . なら付けない）。
fn go_join(root: &Path, rel: &str) -> String {
    let r = root.to_string_lossy();
    if r == "." || r.is_empty() { rel.to_string() } else { format!("{}/{rel}", r.trim_end_matches('/')) }
}

static RE_PARAMS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\(.*\)|\[.*\])$").unwrap());

/// JUnit のテスト名から、引数の表示（JUnit 5 の "name()"・pytest の "name[case]"）を外す。
fn base_name(n: &str) -> String {
    RE_PARAMS.replace_all(n.trim(), "").trim().to_string()
}

/// テストの名前（tests の鍵）が、受入基準に結び付いたテスト r に当たるか。
///   - Go・cargo test：名前がそのまま一致する
///   - cargo test：鍵（テストのパス）が "::" + テストの名前で終わる（tests::ac_0001_01 と ac_0001_01、a::tests::x と tests::x）
///   - JUnit：「クラス名#テスト名」のテスト名（引数の表示を外したもの）が一致するか、
///     テスト名が、describe の名前などを前に付けた形（"<describe> <title>"・"<describe> > <title>"）で終わる
fn matches(key: &str, r: &TestRef) -> bool {
    if key == r.test {
        return true;
    }
    let Some(i) = key.rfind('#') else {
        let t = r.test.trim();
        return !t.is_empty() && key.contains("::") && key.ends_with(&format!("::{t}"));
    };
    let name = base_name(&key[i + 1..]);
    let t = r.test.trim();
    name == t || name.ends_with(&format!(" {t}")) || name.ends_with(&format!(">{t}"))
}

/// JUnit の鍵のクラス名の部分。
fn class_of(key: &str) -> &str {
    key.rfind('#').map_or("", |i| &key[..i])
}

/// Rust のファイルのモジュールのパス（src/a/b.rs → a::b、src/a/mod.rs → a、src/lib.rs・tests/x.rs → 空）。
fn rust_module(file: &str) -> String {
    let f = file.replace('\\', "/");
    let rest = match f.rfind("/src/").map(|i| i + 5).or(f.starts_with("src/").then_some(4)) {
        Some(i) => &f[i..],
        None => return String::new(), // tests/ の結合テストは、ファイルごとに別のバイナリで、根に並ぶ
    };
    let rest = rest.strip_suffix(".rs").unwrap_or(rest);
    let mut parts: Vec<&str> = rest.split('/').collect();
    if matches!(parts.last(), Some(&"mod")) || (parts.len() == 1 && matches!(parts[0], "lib" | "main")) {
        parts.pop();
    }
    parts.join("::")
}

/// r に当たるテストの結果を集める。同じ名前のテストが複数のクラスにあるときは、
/// r のファイル名（拡張子を除く）をクラス名に含むものに絞る（Java の OrderTest.java → com.shop.OrderTest など）。
/// Rust（.rs）は、ファイルのモジュールのパスで始まるテストのパスに絞る。
pub(super) fn lookup(tests: &BTreeMap<String, String>, r: &TestRef) -> Vec<String> {
    lookup_names(tests, r).into_iter().map(|k| tests[&k].clone()).collect()
}

/// 受入基準に結び付いたテストの、受領証の中の名前。
pub fn lookup_names(tests: &BTreeMap<String, String>, r: &TestRef) -> Vec<String> {
    let mut hit: Vec<&String> = tests.keys().filter(|k| matches(k, r)).collect();
    if hit.len() > 1 && !r.file.is_empty() {
        let narrowed: Vec<&String> = if r.file.ends_with(".rs") {
            let m = rust_module(&r.file);
            if m.is_empty() { vec![] } else { hit.iter().copied().filter(|k| k.starts_with(&format!("{m}::"))).collect() }
        } else if r.file.ends_with(".go") {
            // 鍵の # の前はパッケージのパス。テストのファイルのフォルダーと、後ろからいちばん長く合うもの
            let dir = r.file.rsplit_once('/').map_or("", |(d, _)| d);
            let common = |k: &str| class_of(k).rsplit('/').zip(dir.rsplit('/')).take_while(|(a, b)| a == b).count();
            let best = hit.iter().map(|k| common(k)).max().unwrap_or(0);
            if best == 0 && !dir.is_empty() {
                vec![]
            } else if best == 0 {
                // 根のパッケージ：パスがいちばん短い
                let short = hit.iter().map(|k| class_of(k).len()).min().unwrap_or(0);
                hit.iter().copied().filter(|k| class_of(k).len() == short).collect()
            } else {
                hit.iter().copied().filter(|k| common(k) == best).collect()
            }
        } else {
            let b = base(&r.file);
            let stem = b.strip_suffix(ext(b)).unwrap_or(b);
            let stem = stem.strip_suffix(".test").unwrap_or(stem); // payment.test.ts
            let stem = stem.strip_suffix(".spec").unwrap_or(stem);
            hit.iter().copied().filter(|k| {
                let c = class_of(k);
                !c.is_empty() && c.contains(stem)
            })
            .collect()
        };
        if !narrowed.is_empty() {
            hit = narrowed;
        }
    }
    hit.into_iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_modules() {
        assert_eq!(rust_module("src/lib.rs"), "");
        assert_eq!(rust_module("src/a/b.rs"), "a::b");
        assert_eq!(rust_module("src/a/mod.rs"), "a");
        assert_eq!(rust_module("crates/x/src/a.rs"), "a");
        assert_eq!(rust_module("tests/it.rs"), "");
    }

    #[test]
    fn since_filters_old_files() {
        let root = std::env::temp_dir().join(format!("sdh-junit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("r")).unwrap();
        std::fs::write(root.join("r/a.xml"), r#"<testsuite><testcase classname="C" name="t"/></testsuite>"#).unwrap();
        let (res, read) = read_junit_files(&root, &["r/*.xml".into()], SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
        assert_eq!(read, vec!["r/a.xml"]);
        assert_eq!(res["C#t"], "pass");
        let (res, read) = read_junit_files(&root, &["r/*.xml".into()], SystemTime::now() + std::time::Duration::from_secs(60)).unwrap();
        assert!(res.is_empty() && read.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}

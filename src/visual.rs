//! 目視（AI が読んで書いた観測事実。.sdh/visual/*.ndjson）を読み、確かめる（03 の「目視の固定」）。
//! sdh コマンドは AI を呼ばない。目視をやり直すのは、プラグインの skill の役目（05）。

use std::collections::BTreeMap;
use std::path::Path;

use crate::fact::{self, Content, Evidence, Fact};
use crate::gojson::{self, ToJson, Value};
use crate::telescope::{self, Scope};
use crate::util::{glob, join, q};

/// 目視を置くフォルダー（根からの相対パス）。
pub const DIR: &str = ".sdh/visual";

/// 観測事実の種類（03）。
pub const KINDS: &[&str] = &["component", "relation", "capability", "state", "effect", "authority", "contract", "convention", "translation", "runtime", "trace"];

pub const STATUS_OK: &str = "ok";
pub const STATUS_STALE: &str = "stale";
pub const STATUS_INVALID: &str = "invalid";

/// 目視の 1 行。
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// .sdh/visual/… の相対パス
    pub file: String,
    pub line: usize,
    pub fact: Fact,
    /// 出典のファイル（根からの相対パス）
    pub source: String,
    /// ok / stale / invalid
    pub status: String,
    /// stale・invalid の理由
    pub reason: String,
}

/// 中身の無い観測事実（Go の fact.Fact{}）。
fn empty_fact() -> Fact {
    Fact {
        id: String::new(),
        kind: String::new(),
        axis: String::new(),
        subject: String::new(),
        predicate: String::new(),
        content: Content { value: Value::Null, evidence: Evidence::default() },
    }
}

/// 目視のファイルをすべて読み、行ごとに確かめる。
pub fn load(root: &Path) -> Vec<Entry> {
    let files = glob(root, &format!("{DIR}/*.ndjson"));
    let mut digests: BTreeMap<String, String> = BTreeMap::new();
    let mut line_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = vec![];
    for rel in files {
        let b = match std::fs::read(join(root, &rel)) {
            Ok(b) => b,
            Err(_) => {
                out.push(Entry { file: rel, line: 0, fact: empty_fact(), source: String::new(), status: STATUS_INVALID.into(), reason: "読めない".into() });
                continue;
            }
        };
        let text = String::from_utf8_lossy(&b);
        // bufio.Scanner と同じく、改行で分け、最後の空行は数えない
        let mut lines: Vec<&str> = text.split('\n').collect();
        if lines.last() == Some(&"") {
            lines.pop();
        }
        for (i, l) in lines.iter().enumerate() {
            let line = l.trim();
            if line.is_empty() {
                continue;
            }
            out.push(check(root, &rel, i + 1, line, &mut digests, &mut line_counts));
        }
    }
    out
}

/// Go の json の項目の引き方（大文字と小文字を区別しない一致も受け付け、後に書いたものが勝つ）。
fn field<'a>(kv: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    kv.iter().rev().find(|(k, _)| k == name || k.eq_ignore_ascii_case(name)).map(|(_, v)| v)
}

/// 文字列の項目（null・無しは空）。文字列でなければ Err。
fn str_field(kv: &[(String, Value)], name: &str) -> Result<String, ()> {
    match field(kv, name) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::Str(s)) => Ok(s.clone()),
        _ => Err(()),
    }
}

/// 行の最初の JSON の値を読む（Go の json.Decoder と同じく、後ろの余りは見ない）。
fn first_value(line: &str) -> Result<Value, String> {
    if let Ok(v) = gojson::parse(line) {
        return Ok(v);
    }
    let b = line.as_bytes();
    if !matches!(b.first(), Some(b'{') | Some(b'[')) {
        return Err("読めない".into());
    }
    let (mut depth, mut in_str, mut esc) = (0i64, false, false);
    for (i, &c) in b.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return gojson::parse(&line[..=i]);
                }
            }
            _ => {}
        }
    }
    Err("読めない".into())
}

/// Go の any に読んだ値と同じにする（マップはキーの順、数は float64）。
fn normalize(v: Value) -> Value {
    match v {
        Value::Int(i) if (i as f64) as i64 != i || i.unsigned_abs() > (1u64 << 53) => Value::Float(i as f64),
        Value::Arr(a) => Value::Arr(a.into_iter().map(normalize).collect()),
        Value::Obj(kv) => Value::map(kv.into_iter().map(|(k, v)| (k, normalize(v)))),
        v => v,
    }
}

fn check(root: &Path, file: &str, n: usize, line: &str, digests: &mut BTreeMap<String, String>, line_counts: &mut BTreeMap<String, usize>) -> Entry {
    let mut e = Entry { file: file.into(), line: n, fact: empty_fact(), source: String::new(), status: STATUS_INVALID.into(), reason: String::new() };
    let raw = match first_value(line) {
        Ok(Value::Obj(kv)) => kv,
        Ok(Value::Null) => vec![],
        _ => {
            e.reason = "JSON として読めない".into();
            return e;
        }
    };
    let strs: Result<Vec<String>, ()> = ["kind", "axis", "subject", "predicate"].iter().map(|k| str_field(&raw, k)).collect();
    let Ok(strs) = strs else {
        e.reason = "JSON として読めない".into();
        return e;
    };
    let (kind, axis, subject, predicate) = (&strs[0], &strs[1], &strs[2], &strs[3]);
    // content は、オブジェクトか null でなければならない。evidence も同じ
    let content_kv: Vec<(String, Value)> = match field(&raw, "content") {
        Some(Value::Obj(kv)) => kv.clone(),
        Some(Value::Null) => vec![],
        _ => {
            e.reason = "content が無いか、形が違う".into();
            return e;
        }
    };
    let ev_kv: Vec<(String, Value)> = match field(&content_kv, "evidence") {
        Some(Value::Obj(kv)) => kv.clone(),
        None | Some(Value::Null) => vec![],
        _ => {
            e.reason = "content が無いか、形が違う".into();
            return e;
        }
    };
    let evs: Result<Vec<String>, ()> = ["origin", "source", "digest"].iter().map(|k| str_field(&ev_kv, k)).collect();
    let Ok(evs) = evs else {
        e.reason = "content が無いか、形が違う".into();
        return e;
    };
    let (origin, source, digest) = (&evs[0], &evs[1], &evs[2]);
    let value = field(&content_kv, "value").cloned().map(normalize).unwrap_or(Value::Null);

    if kind.is_empty() || axis.is_empty() || subject.is_empty() || predicate.is_empty() {
        e.reason = "kind・axis・subject・predicate のどれかが無い".into();
        return e;
    }
    if !KINDS.contains(&kind.as_str()) {
        e.reason = format!("kind {} は観測事実の種類にない", q(kind));
        return e;
    }
    if origin != "visual" {
        e.reason = "evidence.origin は visual でなければならない".into();
        return e;
    }
    if source.is_empty() || digest.is_empty() {
        e.reason = "evidence の source か digest が無い".into();
        return e;
    }
    let (src, src_line) = split_source(source);
    e.source = src.clone();
    if src.split(['/', '\\']).any(|x| x == "..") || Path::new(&src).is_absolute() {
        e.reason = "出典のパスは、根からの相対パスでなければならない".into();
        return e;
    }
    if !digests.contains_key(&src) {
        match std::fs::read(join(root, &src)) {
            Ok(b) => {
                digests.insert(src.clone(), telescope::digest(&b));
                line_counts.insert(src.clone(), b.iter().filter(|&&c| c == b'\n').count() + 1);
            }
            Err(_) => {
                digests.insert(src.clone(), String::new());
            }
        }
    }
    let cur = digests[&src].clone();
    if cur.is_empty() {
        e.reason = format!("出典のファイル {src} が無い");
        return e;
    }
    let count = line_counts.get(&src).copied().unwrap_or(0) as i64;
    if src_line < 0 || src_line > count {
        e.reason = format!("出典の行 {src_line} が、{src} に無い");
        return e;
    }
    let ev = Evidence { origin: fact::ORIGIN_VISUAL.into(), source: source.clone(), digest: digest.clone(), observer: format!("{file}#{n}") };
    e.fact = Fact::new(kind, axis, subject, predicate, value, ev);
    if *digest != cur {
        e.status = STATUS_STALE.into();
        e.reason = "出典のファイルが、目視の後に変わった".into();
        return e;
    }
    e.status = STATUS_OK.into();
    e
}

/// 出典（path:行）を、パスと行に分ける。行が無ければ 0。
fn split_source(s: &str) -> (String, i64) {
    let Some(i) = s.rfind(':') else { return (s.into(), 0) };
    match go_atoi(&s[i + 1..]) {
        Some(n) => (s[..i].into(), n),
        None => (s.into(), 0),
    }
}

/// Go の strconv.Atoi（符号を受け付ける）。
fn go_atoi(s: &str) -> Option<i64> {
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    if body.is_empty() || !body.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// 目視が要る部分。
#[derive(Debug, Clone, PartialEq)]
pub struct PlanItem {
    pub file: String,
    /// 目視の evidence.digest に写す、今のハッシュ値
    pub digest: String,
    /// no_visual（目視が無い）/ stale（目視が古い）
    pub reason: String,
}

impl ToJson for PlanItem {
    fn to_json(&self) -> Value {
        Value::Obj(vec![("file".into(), Value::str(&self.file)), ("digest".into(), Value::str(&self.digest)), ("reason".into(), Value::str(&self.reason))])
    }
}

/// 目視が要るファイルを返す。
/// 読み方が目視（by: visual）の言語のファイルで、新しい目視が 1 つも無いもの（no_visual）と、
/// 言語に関係なく、古い目視があるもの（stale）。visual_langs は、言語 → 拡張子（小文字）。
pub fn plan(sc: &Scope, visual_langs: &BTreeMap<String, Vec<String>>, entries: &[Entry]) -> Vec<PlanItem> {
    let mut fresh = std::collections::BTreeSet::new();
    let mut stale = std::collections::BTreeSet::new();
    for e in entries {
        match e.status.as_str() {
            STATUS_OK => {
                fresh.insert(e.source.as_str());
            }
            STATUS_STALE => {
                stale.insert(e.source.as_str());
            }
            _ => {}
        }
    }
    let mut need: BTreeMap<String, &str> = BTreeMap::new();
    for f in &sc.files {
        let lower = f.to_lowercase();
        for exts in visual_langs.values() {
            for x in exts {
                if lower.ends_with(x.as_str()) && !fresh.contains(f.as_str()) {
                    need.insert(f.clone(), "no_visual");
                }
            }
        }
    }
    for f in stale {
        need.insert(f.to_string(), "stale");
    }
    let mut out = vec![];
    for (f, why) in need {
        let Ok(b) = std::fs::read(join(&sc.root, &f)) else { continue };
        out.push(PlanItem { digest: telescope::digest(&b), file: f, reason: why.into() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sdh-visual-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn load_and_plan() {
        let root = tmp("lp");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join(DIR)).unwrap();
        std::fs::write(root.join("src/a.cob"), "L1\nL2\n").unwrap();
        std::fs::write(root.join("src/b.cob"), "X\n").unwrap();
        std::fs::write(root.join("src/c.cob"), "Y\n").unwrap();
        let da = telescope::digest(b"L1\nL2\n");
        let lines = [
            format!(r#"{{"kind":"component","axis":"structure","subject":"A","predicate":"is_unit","content":{{"value":{{"z":1,"a":"x"}},"evidence":{{"origin":"visual","source":"src/a.cob:2","digest":"{da}"}}}}}} trailing"#),
            r#"{"kind":"component","axis":"s","subject":"B","predicate":"p","content":{"value":1,"evidence":{"origin":"visual","source":"src/b.cob:1","digest":"sha256:old"}}}"#.to_string(),
            r#"not json"#.to_string(),
            String::new(),
            r#"{"kind":"nope","axis":"s","subject":"B","predicate":"p","content":{"evidence":{"origin":"visual","source":"src/b.cob","digest":"d"}}}"#.to_string(),
            r#"{"kind":"component","axis":"s","subject":"B","predicate":"p"}"#.to_string(),
            format!(r#"{{"kind":"component","axis":"s","subject":"A","predicate":"p","content":{{"evidence":{{"origin":"visual","source":"src/a.cob:9","digest":"{da}"}}}}}}"#),
            r#"{"kind":"component","axis":"s","subject":"A","predicate":"p","content":{"evidence":{"origin":"visual","source":"../x:1","digest":"d"}}}"#.to_string(),
        ];
        std::fs::write(root.join(DIR).join("x.ndjson"), lines.join("\n") + "\n").unwrap();
        let es = load(&root);
        let got: Vec<(usize, &str, &str)> = es.iter().map(|e| (e.line, e.status.as_str(), e.reason.as_str())).collect();
        assert_eq!(
            got,
            vec![
                (1, "ok", ""),
                (2, "stale", "出典のファイルが、目視の後に変わった"),
                (3, "invalid", "JSON として読めない"),
                (5, "invalid", "kind \"nope\" は観測事実の種類にない"),
                (6, "invalid", "content が無いか、形が違う"),
                (7, "invalid", "出典の行 9 が、src/a.cob に無い"),
                (8, "invalid", "出典のパスは、根からの相対パスでなければならない"),
            ]
        );
        assert_eq!(es[0].fact.content.evidence.observer, ".sdh/visual/x.ndjson#1");
        assert_eq!(gojson::marshal(&es[0].fact.content.value), r#"{"a":"x","z":1}"#);

        let code = crate::spec::FieldCode { include: vec!["src/**".into()], ..Default::default() };
        let sc = Scope::new(&root, Some(&code));
        assert_eq!(sc.files, vec!["src/a.cob", "src/b.cob", "src/c.cob"]);
        let langs: BTreeMap<String, Vec<String>> = [("netcobol".to_string(), vec![".cob".to_string()])].into_iter().collect();
        let p = plan(&sc, &langs, &es);
        let got: Vec<(&str, &str)> = p.iter().map(|x| (x.file.as_str(), x.reason.as_str())).collect();
        assert_eq!(got, vec![("src/b.cob", "stale"), ("src/c.cob", "no_visual")]);
        assert_eq!(gojson::marshal(&p[1].to_json()), format!(r#"{{"file":"src/c.cob","digest":"{}","reason":"no_visual"}}"#, telescope::digest(b"Y\n")));
        let _ = std::fs::remove_dir_all(&root);
    }
}

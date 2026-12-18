//! 合格の根拠と、コードの品質の指標（カバレッジ・静的解析）を読む。
//!
//! - 合格の根拠：テストが実行中に出力した文（go test -json の Output、cargo test -- --show-output の「---- 名前 stdout ----」、
//!   JUnit の XML の system-out）を、テストの名前ごとに残す。テストは、確かめた実際の値を出力する（sdh-implement の決まり）。
//! - カバレッジ：Go の coverprofile・LCOV・Cobertura の XML・JaCoCo の XML を読み、ファイルごとの「通った数 / 全体の数」にする。
//! - 静的解析：SARIF・go vet -json・cargo clippy --message-format=json・ESLint の JSON を読み、指摘の一覧にする。
//!
//! どれも、受領証（sdh attest）に入れる。入れていない受領証では、無い（実施していない）ものとして扱う。

use std::collections::BTreeMap;
use std::path::Path;

use crate::gojson::{self, Value};

/// テストの出力として残す長さの上限（字）。
const MAX_EVIDENCE: usize = 3000;

fn cap(s: &str) -> String {
    let s = s.trim_end();
    if s.chars().count() <= MAX_EVIDENCE {
        return s.to_string();
    }
    let mut o: String = s.chars().take(MAX_EVIDENCE).collect();
    o.push_str("\n…（長いので切りました）");
    o
}

/// go test -json の出力から、テストごとの出力（t.Log などの行）を読む。サブテスト（TestX/case）の出力は親に入れる。
/// 「=== RUN」などの進み具合の行は除く。
pub fn evidence_go(out: &[u8]) -> BTreeMap<String, String> {
    let mut res: BTreeMap<String, String> = BTreeMap::new();
    for line in out.split(|&c| c == b'\n') {
        let line = String::from_utf8_lossy(line);
        let Ok(v) = gojson::parse(line.trim_end_matches('\r')) else { continue };
        let (Some(action), Some(test), Some(output)) = (v.get("Action").and_then(Value::as_str), v.get("Test").and_then(Value::as_str), v.get("Output").and_then(Value::as_str)) else { continue };
        if action != "output" || test.is_empty() {
            continue;
        }
        let t = output.trim_start();
        // 進み具合と、合否の行（--- PASS など）は根拠ではない（合否は別に記録する）
        if t.starts_with("=== ") || t.starts_with("--- ") || t.starts_with("PASS") || t.starts_with("FAIL") || t.starts_with("coverage:") {
            continue;
        }
        let parent = test.split('/').next().unwrap_or(test).to_string();
        res.entry(parent).or_default().push_str(output);
    }
    res.into_iter().map(|(k, v)| (k, cap(&v))).filter(|(_, v)| !v.is_empty()).collect()
}

/// cargo test の出力（-- --show-output を付けたもの）から、テストごとの出力（「---- 名前 stdout ----」の後の行）を読む。
pub fn evidence_cargo(out: &[u8]) -> BTreeMap<String, String> {
    let text = String::from_utf8_lossy(out);
    let mut res: BTreeMap<String, String> = BTreeMap::new();
    let mut cur: Option<String> = None;
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("---- ").and_then(|l| l.strip_suffix(" stdout ----")) {
            cur = Some(name.to_string());
            continue;
        }
        // 区切り（successes: / failures: / test result:）で終わる
        if line.starts_with("successes:") || line.starts_with("failures:") || line.starts_with("test result:") || line.starts_with("running ") {
            cur = None;
            continue;
        }
        if let Some(n) = &cur {
            let e = res.entry(n.clone()).or_default();
            e.push_str(line);
            e.push('\n');
        }
    }
    res.into_iter().map(|(k, v)| (k, cap(&v))).filter(|(_, v)| !v.is_empty()).collect()
}

/// JUnit の XML から、テストごとの出力（testcase の中の system-out）を読む。名前は「クラス名#テスト名」。
pub fn evidence_junit(b: &[u8]) -> BTreeMap<String, String> {
    let text = String::from_utf8_lossy(b);
    let re_case = regex::Regex::new(r#"(?s)<testcase\b([^>]*?)(?:/>|>(.*?)</testcase>)"#).expect("正規表現");
    let re_attr = regex::Regex::new(r#"\b(name|classname)="([^"]*)""#).expect("正規表現");
    let re_out = regex::Regex::new(r#"(?s)<system-out>(.*?)</system-out>"#).expect("正規表現");
    let mut res = BTreeMap::new();
    for c in re_case.captures_iter(&text) {
        let (mut name, mut class) = (String::new(), String::new());
        for a in re_attr.captures_iter(&c[1]) {
            if &a[1] == "name" {
                name = unescape_xml(&a[2]);
            } else {
                class = unescape_xml(&a[2]);
            }
        }
        let Some(body) = c.get(2) else { continue };
        let out: String = re_out.captures_iter(body.as_str()).map(|o| unescape_xml(o[1].trim_start_matches("<![CDATA[").trim_end_matches("]]>"))).collect::<Vec<_>>().join("\n");
        if !out.trim().is_empty() {
            res.insert(format!("{class}#{name}"), cap(&out));
        }
    }
    res
}

fn unescape_xml(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

// ---------------------------------------------------------------- カバレッジ

/// カバレッジ。ファイル（リポジトリの根からの相対）ごとの、通った数と全体の数。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Coverage {
    /// 読んだ形（go-coverprofile・lcov・cobertura・jacoco）
    pub format: String,
    /// 数える単位（statements・lines）
    pub unit: String,
    pub files: BTreeMap<String, (u64, u64)>,
}

impl Coverage {
    pub fn total(&self) -> (u64, u64) {
        self.files.values().fold((0, 0), |(a, b), (c, t)| (a + c, b + t))
    }
    pub fn to_json(&self) -> Value {
        Value::Obj(vec![
            ("format".into(), Value::str(&self.format)),
            ("unit".into(), Value::str(&self.unit)),
            ("files".into(), Value::Obj(self.files.iter().map(|(k, (c, t))| (k.clone(), Value::Arr(vec![Value::Int(*c as i64), Value::Int(*t as i64)]))).collect())),
        ])
    }
    pub fn from_json(v: &Value) -> Option<Coverage> {
        let files = match v.get("files") {
            Some(Value::Obj(kv)) => kv
                .iter()
                .filter_map(|(k, x)| {
                    let a = x.as_arr()?;
                    Some((k.clone(), (a.first()?.as_f64()? as u64, a.get(1)?.as_f64()? as u64)))
                })
                .collect(),
            _ => BTreeMap::new(),
        };
        Some(Coverage { format: v.get("format")?.as_str()?.to_string(), unit: v.get("unit").and_then(Value::as_str).unwrap_or("").to_string(), files })
    }
    /// 足し合わせる（複数の言語のカバレッジを 1 つの受領証に入れるため）。
    pub fn merge(&mut self, o: Coverage) {
        if self.format.is_empty() {
            self.format = o.format;
            self.unit = o.unit;
        } else if !self.format.split('+').any(|f| f == o.format) {
            self.format = format!("{}+{}", self.format, o.format);
            if self.unit != o.unit {
                self.unit = format!("{}+{}", self.unit, o.unit);
            }
        }
        for (k, (c, t)) in o.files {
            let e = self.files.entry(k).or_insert((0, 0));
            e.0 += c;
            e.1 += t;
        }
    }
}

/// パスを、リポジトリの根からの相対にする（file:// や絶対パス、Go のモジュールのパスを外す）。
fn rel(root: &Path, module: &str, p: &str) -> String {
    let p = p.strip_prefix("file://").unwrap_or(p).replace('\\', "/");
    if !module.is_empty()
        && let Some(r) = p.strip_prefix(&format!("{module}/"))
    {
        return r.to_string();
    }
    for r in [root.to_path_buf(), root.canonicalize().unwrap_or_else(|_| root.to_path_buf())] {
        let r = r.to_string_lossy().replace('\\', "/");
        if let Some(x) = p.strip_prefix(&format!("{}/", r.trim_end_matches('/'))) {
            return x.to_string();
        }
    }
    p.trim_start_matches("./").to_string()
}

fn go_module(root: &Path) -> String {
    std::fs::read_to_string(root.join("go.mod")).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("module ").map(|m| m.trim().to_string()))).unwrap_or_default()
}

/// カバレッジのファイルを読む（形は中身から決める）。
pub fn parse_coverage(root: &Path, text: &str) -> Result<Coverage, String> {
    let t = text.trim_start();
    if t.starts_with("mode:") {
        return Ok(go_coverprofile(root, text));
    }
    if text.lines().any(|l| l.starts_with("SF:")) {
        return Ok(lcov(root, text));
    }
    if t.contains("<coverage") && t.contains("line-rate") {
        return Ok(cobertura(root, text));
    }
    if t.contains("<report") && t.contains("<counter") {
        return Ok(jacoco(text));
    }
    Err("カバレッジの形が分かりません（Go の coverprofile・LCOV・Cobertura の XML・JaCoCo の XML を読めます）".into())
}

fn go_coverprofile(root: &Path, text: &str) -> Coverage {
    let module = go_module(root);
    // 同じ区間が複数回出る（-coverpkg）ので、区間ごとに 1 回だけ数え、どれかで通っていれば通ったとする
    let mut blocks: BTreeMap<String, (u64, bool)> = BTreeMap::new();
    for l in text.lines().skip(1) {
        let mut it = l.rsplitn(3, ' ');
        let (Some(count), Some(n), Some(pos)) = (it.next(), it.next(), it.next()) else { continue };
        let (Ok(count), Ok(n)) = (count.parse::<u64>(), n.parse::<u64>()) else { continue };
        let e = blocks.entry(pos.to_string()).or_insert((n, false));
        e.1 |= count > 0;
    }
    let mut files: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for (pos, (n, hit)) in blocks {
        let file = rel(root, &module, pos.split(':').next().unwrap_or(&pos));
        let e = files.entry(file).or_insert((0, 0));
        e.1 += n;
        if hit {
            e.0 += n;
        }
    }
    Coverage { format: "go-coverprofile".into(), unit: "statements".into(), files }
}

fn lcov(root: &Path, text: &str) -> Coverage {
    let mut files = BTreeMap::new();
    let (mut cur, mut lf, mut lh) = (String::new(), 0u64, 0u64);
    for l in text.lines() {
        if let Some(p) = l.strip_prefix("SF:") {
            cur = rel(root, "", p.trim());
            lf = 0;
            lh = 0;
        } else if let Some(n) = l.strip_prefix("LF:") {
            lf = n.trim().parse().unwrap_or(0);
        } else if let Some(n) = l.strip_prefix("LH:") {
            lh = n.trim().parse().unwrap_or(0);
        } else if l.trim() == "end_of_record" && !cur.is_empty() {
            let e: &mut (u64, u64) = files.entry(cur.clone()).or_insert((0, 0));
            e.0 += lh;
            e.1 += lf;
        }
    }
    Coverage { format: "lcov".into(), unit: "lines".into(), files }
}

fn cobertura(root: &Path, text: &str) -> Coverage {
    let re_class = regex::Regex::new(r#"(?s)<class\b[^>]*\bfilename="([^"]+)"[^>]*>(.*?)</class>"#).expect("正規表現");
    let re_line = regex::Regex::new(r#"<line\b[^>]*\bhits="([0-9]+)""#).expect("正規表現");
    let mut files: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for c in re_class.captures_iter(text) {
        let e = files.entry(rel(root, "", &c[1])).or_insert((0, 0));
        for l in re_line.captures_iter(&c[2]) {
            e.1 += 1;
            if l[1].parse::<u64>().unwrap_or(0) > 0 {
                e.0 += 1;
            }
        }
    }
    Coverage { format: "cobertura".into(), unit: "lines".into(), files }
}

fn jacoco(text: &str) -> Coverage {
    let re_pkg = regex::Regex::new(r#"(?s)<package\b[^>]*\bname="([^"]*)"[^>]*>(.*?)</package>"#).expect("正規表現");
    let re_src = regex::Regex::new(r#"(?s)<sourcefile\b[^>]*\bname="([^"]+)"[^>]*>(.*?)</sourcefile>"#).expect("正規表現");
    let re_cnt = regex::Regex::new(r#"<counter\b[^>]*\btype="LINE"[^>]*\bmissed="([0-9]+)"[^>]*\bcovered="([0-9]+)""#).expect("正規表現");
    let mut files = BTreeMap::new();
    for p in re_pkg.captures_iter(text) {
        for s in re_src.captures_iter(&p[2]) {
            if let Some(c) = re_cnt.captures(&s[2]) {
                let (m, cv): (u64, u64) = (c[1].parse().unwrap_or(0), c[2].parse().unwrap_or(0));
                files.insert(format!("{}/{}", &p[1], &s[1]).trim_start_matches('/').to_string(), (cv, m + cv));
            }
        }
    }
    Coverage { format: "jacoco".into(), unit: "lines".into(), files }
}

// ---------------------------------------------------------------- 静的解析

/// 静的解析の指摘。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Finding {
    pub tool: String,
    pub rule: String,
    /// error・warning・note
    pub level: String,
    pub file: String,
    pub line: u64,
    pub message: String,
}

/// 静的解析の結果。tools は実行した道具（指摘が 0 件でも、実行したことを残す）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lint {
    pub tools: Vec<String>,
    pub findings: Vec<Finding>,
}

impl Lint {
    pub fn to_json(&self) -> Value {
        Value::Obj(vec![
            ("tools".into(), Value::strs(&self.tools)),
            (
                "findings".into(),
                Value::Arr(
                    self.findings
                        .iter()
                        .map(|f| {
                            Value::Obj(vec![
                                ("tool".into(), Value::str(&f.tool)),
                                ("rule".into(), Value::str(&f.rule)),
                                ("level".into(), Value::str(&f.level)),
                                ("file".into(), Value::str(&f.file)),
                                ("line".into(), Value::Int(f.line as i64)),
                                ("message".into(), Value::str(&f.message)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }
    pub fn from_json(v: &Value) -> Option<Lint> {
        let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let tools = v.get("tools")?.as_arr()?.iter().filter_map(|x| x.as_str().map(String::from)).collect();
        let findings = v
            .get("findings")
            .and_then(Value::as_arr)
            .map(|a| a.iter().map(|x| Finding { tool: s(x, "tool"), rule: s(x, "rule"), level: s(x, "level"), file: s(x, "file"), line: x.get("line").and_then(Value::as_f64).unwrap_or(0.0) as u64, message: s(x, "message") }).collect())
            .unwrap_or_default();
        Some(Lint { tools, findings })
    }
    pub fn merge(&mut self, o: Lint) {
        for t in o.tools {
            if !self.tools.contains(&t) {
                self.tools.push(t);
            }
        }
        self.findings.extend(o.findings);
    }
}

/// 静的解析の結果のファイルを読む（形は中身から決める）。
pub fn parse_lint(root: &Path, text: &str) -> Result<Lint, String> {
    let t = text.trim_start();
    if t.starts_with('{')
        && let Ok(v) = gojson::parse(t.trim_end())
    {
        if v.get("runs").is_some() {
            return Ok(sarif(root, &v));
        }
    }
    if t.starts_with('[')
        && let Ok(v) = gojson::parse(t.trim_end())
        && v.as_arr().is_some_and(|a| a.iter().any(|x| x.get("filePath").is_some()) || a.is_empty())
    {
        return Ok(eslint(root, &v));
    }
    if text.lines().any(|l| l.contains("\"reason\":\"compiler-message\"") || l.contains("\"reason\": \"compiler-message\"")) {
        return Ok(clippy(root, text));
    }
    if text.lines().any(|l| l.starts_with("# ")) || t.starts_with('{') {
        if let Some(l) = go_vet(root, text) {
            return Ok(l);
        }
    }
    Err("静的解析の結果の形が分かりません（SARIF・go vet -json・cargo clippy --message-format=json・ESLint の JSON を読めます）".into())
}

fn sarif(root: &Path, v: &Value) -> Lint {
    let mut l = Lint::default();
    for run in v.get("runs").and_then(Value::as_arr).into_iter().flatten() {
        let tool = run.get("tool").and_then(|t| t.get("driver")).and_then(|d| d.get("name")).and_then(Value::as_str).unwrap_or("sarif").to_string();
        if !l.tools.contains(&tool) {
            l.tools.push(tool.clone());
        }
        for r in run.get("results").and_then(Value::as_arr).into_iter().flatten() {
            let loc = r.get("locations").and_then(Value::as_arr).and_then(|a| a.first()).and_then(|x| x.get("physicalLocation"));
            let file = loc.and_then(|p| p.get("artifactLocation")).and_then(|a| a.get("uri")).and_then(Value::as_str).unwrap_or("");
            let line = loc.and_then(|p| p.get("region")).and_then(|r| r.get("startLine")).and_then(Value::as_f64).unwrap_or(0.0) as u64;
            l.findings.push(Finding {
                tool: tool.clone(),
                rule: r.get("ruleId").and_then(Value::as_str).unwrap_or("").to_string(),
                level: r.get("level").and_then(Value::as_str).unwrap_or("warning").to_string(),
                file: rel(root, "", file),
                line,
                message: r.get("message").and_then(|m| m.get("text")).and_then(Value::as_str).unwrap_or("").to_string(),
            });
        }
    }
    l
}

fn eslint(root: &Path, v: &Value) -> Lint {
    let mut l = Lint { tools: vec!["eslint".into()], findings: vec![] };
    for f in v.as_arr().into_iter().flatten() {
        let file = rel(root, "", f.get("filePath").and_then(Value::as_str).unwrap_or(""));
        for m in f.get("messages").and_then(Value::as_arr).into_iter().flatten() {
            let sev = m.get("severity").and_then(Value::as_f64).unwrap_or(1.0);
            l.findings.push(Finding {
                tool: "eslint".into(),
                rule: m.get("ruleId").and_then(Value::as_str).unwrap_or("").to_string(),
                level: if sev >= 2.0 { "error" } else { "warning" }.into(),
                file: file.clone(),
                line: m.get("line").and_then(Value::as_f64).unwrap_or(0.0) as u64,
                message: m.get("message").and_then(Value::as_str).unwrap_or("").to_string(),
            });
        }
    }
    l
}

fn clippy(root: &Path, text: &str) -> Lint {
    let mut l = Lint { tools: vec!["clippy".into()], findings: vec![] };
    for line in text.lines() {
        let Ok(v) = gojson::parse(line) else { continue };
        if v.get("reason").and_then(Value::as_str) != Some("compiler-message") {
            continue;
        }
        let Some(m) = v.get("message") else { continue };
        let level = m.get("level").and_then(Value::as_str).unwrap_or("");
        if !matches!(level, "warning" | "error") {
            continue;
        }
        let span = m.get("spans").and_then(Value::as_arr).and_then(|a| a.iter().find(|s| matches!(s.get("is_primary"), Some(Value::Bool(true)))).or(a.first()));
        // 「warning: N warnings emitted」のような、場所の無いまとめは数えない
        let Some(span) = span else { continue };
        l.findings.push(Finding {
            tool: "clippy".into(),
            rule: m.get("code").and_then(|c| c.get("code")).and_then(Value::as_str).unwrap_or("").to_string(),
            level: level.to_string(),
            file: rel(root, "", span.get("file_name").and_then(Value::as_str).unwrap_or("")),
            line: span.get("line_start").and_then(Value::as_f64).unwrap_or(0.0) as u64,
            message: m.get("message").and_then(Value::as_str).unwrap_or("").to_string(),
        });
    }
    l
}

/// go vet -json の出力（「# パッケージ」の行と、JSON のかたまりが続く）。
fn go_vet(root: &Path, text: &str) -> Option<Lint> {
    let module = go_module(root);
    let mut l = Lint { tools: vec!["go vet".into()], findings: vec![] };
    let mut buf = String::new();
    let mut depth = 0i32;
    let mut seen = false;
    for line in text.lines() {
        if depth == 0 && !line.trim_start().starts_with('{') {
            continue;
        }
        for c in line.chars() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
        buf.push_str(line);
        buf.push('\n');
        if depth <= 0 {
            depth = 0;
            if let Ok(Value::Obj(pkgs)) = gojson::parse(buf.trim()) {
                seen = true;
                for (_, an) in pkgs {
                    let Value::Obj(an) = an else { continue };
                    for (rule, ds) in an {
                        for d in ds.as_arr().into_iter().flatten() {
                            let posn = d.get("posn").and_then(Value::as_str).unwrap_or("");
                            let mut parts = posn.rsplitn(3, ':');
                            let (_col, ln, file) = (parts.next(), parts.next(), parts.next());
                            let (file, line) = match (file, ln) {
                                (Some(f), Some(n)) => (f.to_string(), n.parse().unwrap_or(0)),
                                _ => (posn.to_string(), 0),
                            };
                            l.findings.push(Finding { tool: "go vet".into(), rule: rule.clone(), level: "warning".into(), file: rel(root, &module, &file), line, message: d.get("message").and_then(Value::as_str).unwrap_or("").to_string() });
                        }
                    }
                }
            }
            buf.clear();
        }
    }
    // 指摘が無いと go vet -json は何も出さない（「# パッケージ」の行だけ）。それも実行した結果として受け取る
    (seen || text.lines().any(|l| l.starts_with("# ")) || text.trim().is_empty()).then_some(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evidence_is_read_from_go_cargo_and_junit_output() {
        let go = r#"{"Action":"run","Test":"TestAC_0001_01_X"}
{"Action":"output","Test":"TestAC_0001_01_X","Output":"=== RUN   TestAC_0001_01_X\n"}
{"Action":"output","Test":"TestAC_0001_01_X","Output":"    x_test.go:12: 実際: 終了コード=1 標準エラー=\"koya: bad\"\n"}
{"Action":"output","Test":"TestAC_0001_01_X/case","Output":"    x_test.go:20: 実際: case ok\n"}
{"Action":"output","Test":"TestAC_0001_01_X","Output":"--- PASS: TestAC_0001_01_X (0.01s)\n"}
{"Action":"pass","Test":"TestAC_0001_01_X"}
"#;
        let e = evidence_go(go.as_bytes());
        assert_eq!(e["TestAC_0001_01_X"], "    x_test.go:12: 実際: 終了コード=1 標準エラー=\"koya: bad\"\n    x_test.go:20: 実際: case ok");
        let cargo = b"running 2 tests\ntest tests::ac_0001_01 ... ok\n\nsuccesses:\n\n---- tests::ac_0001_01 stdout ----\n\xe5\xae\x9f\xe9\x9a\x9b: 3\n\n\nsuccesses:\n    tests::ac_0001_01\n\ntest result: ok. 1 passed\n";
        assert_eq!(evidence_cargo(cargo)["tests::ac_0001_01"], "実際: 3");
        let junit = r#"<testsuite><testcase classname="a.B" name="ac_0001_01"><system-out><![CDATA[実際: <ok>]]></system-out></testcase><testcase classname="a.B" name="x"/></testsuite>"#;
        let j = evidence_junit(junit.as_bytes());
        assert_eq!(j.len(), 1);
        assert_eq!(j["a.B#ac_0001_01"], "実際: <ok>");
    }

    #[test]
    fn coverage_formats_are_read_into_files() {
        let root = Path::new("/nonexistent-root");
        let go = "mode: set\nexample.com/m/a/x.go:1.1,2.2 3 1\nexample.com/m/a/x.go:3.1,4.2 2 0\nexample.com/m/a/x.go:3.1,4.2 2 1\nexample.com/m/b/y.go:1.1,2.2 5 0\n";
        let c = go_coverprofile(root, go);
        assert_eq!(c.files.values().copied().collect::<Vec<_>>(), vec![(5, 5), (0, 5)]);
        assert_eq!(c.total(), (5, 10));
        let l = parse_coverage(root, "TN:\nSF:/nonexistent-root/src/a.ts\nLF:10\nLH:7\nend_of_record\n").unwrap();
        assert_eq!(l.files["src/a.ts"], (7, 10));
        let cob = parse_coverage(root, r#"<coverage line-rate="0.5"><packages><package><classes><class filename="src/x.py" line-rate="0.5"><lines><line number="1" hits="1"/><line number="2" hits="0"/></lines></class></classes></package></packages></coverage>"#).unwrap();
        assert_eq!(cob.files["src/x.py"], (1, 2));
        let jac = parse_coverage(root, r#"<report name="r"><package name="com/a"><sourcefile name="X.java"><counter type="LINE" missed="3" covered="7"/></sourcefile></package><counter type="LINE" missed="3" covered="7"/></report>"#).unwrap();
        assert_eq!(jac.files["com/a/X.java"], (7, 10));
        let back = Coverage::from_json(&c.to_json()).unwrap();
        assert_eq!(back, c);
        assert!(parse_coverage(root, "hello").is_err());
    }

    #[test]
    fn lint_formats_are_read_into_findings() {
        let root = Path::new("/r");
        let sarif = r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"golangci-lint"}},"results":[{"ruleId":"errcheck","level":"error","message":{"text":"unchecked"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"a/x.go"},"region":{"startLine":7}}}]}]}]}"#;
        let l = parse_lint(root, sarif).unwrap();
        assert_eq!(l.tools, vec!["golangci-lint"]);
        assert_eq!((l.findings[0].rule.as_str(), l.findings[0].level.as_str(), l.findings[0].file.as_str(), l.findings[0].line), ("errcheck", "error", "a/x.go", 7));
        let vet = "# example.com/m/a\n{\n\t\"example.com/m/a\": {\n\t\t\"printf\": [\n\t\t\t{\n\t\t\t\t\"posn\": \"/r/a/x.go:12:3\",\n\t\t\t\t\"message\": \"bad verb\"\n\t\t\t}\n\t\t]\n\t}\n}\n# example.com/m/b\n";
        let v = parse_lint(root, vet).unwrap();
        assert_eq!((v.findings[0].tool.as_str(), v.findings[0].rule.as_str(), v.findings[0].file.as_str(), v.findings[0].line), ("go vet", "printf", "a/x.go", 12));
        let clean = parse_lint(root, "# example.com/m/a\n# example.com/m/b\n").unwrap();
        assert_eq!((clean.tools.len(), clean.findings.len()), (1, 0));
        let cl = "{\"reason\":\"compiler-artifact\"}\n{\"reason\":\"compiler-message\",\"message\":{\"level\":\"warning\",\"message\":\"needless return\",\"code\":{\"code\":\"clippy::needless_return\"},\"spans\":[{\"file_name\":\"src/a.rs\",\"line_start\":4,\"is_primary\":true}]}}\n{\"reason\":\"compiler-message\",\"message\":{\"level\":\"warning\",\"message\":\"1 warning emitted\",\"code\":null,\"spans\":[]}}\n";
        let c = parse_lint(root, cl).unwrap();
        assert_eq!(c.findings.len(), 1);
        assert_eq!(c.findings[0].rule, "clippy::needless_return");
        let es = r#"[{"filePath":"/r/src/a.ts","messages":[{"ruleId":"no-unused-vars","severity":2,"message":"x is unused","line":3}]}]"#;
        let e = parse_lint(root, es).unwrap();
        assert_eq!((e.findings[0].level.as_str(), e.findings[0].file.as_str()), ("error", "src/a.ts"));
        assert_eq!(Lint::from_json(&e.to_json()).unwrap(), e);
    }
}

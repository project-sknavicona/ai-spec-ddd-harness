//! テストの受領証を作る（04 の「テストの受領証」）。
//! 受領証は、手元で実行したテストのコマンド・結果・対象のコミット・受入基準ごとの合否を .sdh/attest/<コミット>.json に残す。

mod cargo;
mod junit;
mod quality;
mod recheck;

pub use cargo::*;
pub use junit::*;
pub use quality::*;
pub use recheck::*;

use std::collections::BTreeMap;
use std::path::Path;

use crate::gojson::{self, ToJson, Value};
use crate::util::join;

/// 受領証の置き場所。
pub const DIR: &str = ".sdh/attest";

/// 受領証。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Receipt {
    pub format: String,
    pub commit: String,
    /// コミットしていない変更があった
    pub dirty: bool,
    pub command: Vec<String>,
    pub exit_code: i32,
    pub at: String,
    pub tool_version: String,
    /// 結果を読んだ形（go-test-json・cargo-test・junit-xml。複数なら + でつなぐ）
    pub reader: String,
    /// 受入基準の ID → pass / fail / not_run
    pub results: BTreeMap<String, String>,
    /// テストの名前（JUnit は「クラス名#テスト名」、cargo test はテストのパス）→ pass / fail / skip（CI の再実行で照合する）
    pub tests: BTreeMap<String, String>,
    /// 読んだ JUnit の XML（空なら JSON に出さない）
    pub reports: Vec<String>,
    /// テストを動かした環境（OS/アーキテクチャ。空なら JSON に出さない。古い受領証には無い）
    pub env: String,
    /// 合格の根拠：テストの名前 → テストが実行中に出力した文（確かめた実際の値。空なら JSON に出さない）
    pub evidence: BTreeMap<String, String>,
    /// 受入基準に結び付いたテストの名前 → テストのファイル（根拠として、テストのコードを示すため）
    pub sources: BTreeMap<String, String>,
    /// 受入基準の ID → 結び付いたテストの名前（合否を決めたときと同じ対応。空なら JSON に出さない。0.9.14 までの受領証には無い）
    pub links: BTreeMap<String, Vec<String>>,
    /// カバレッジ（None は実施していない）
    pub coverage: Option<Coverage>,
    /// 静的解析（None は実施していない）
    pub lint: Option<Lint>,
}

impl ToJson for Receipt {
    fn to_json(&self) -> Value {
        let mut kv = vec![
            ("format".to_string(), Value::str(&self.format)),
            ("commit".into(), Value::str(&self.commit)),
            ("dirty".into(), Value::Bool(self.dirty)),
            ("command".into(), Value::strs(&self.command)),
            ("exit_code".into(), Value::Int(self.exit_code as i64)),
            ("at".into(), Value::str(&self.at)),
            ("tool_version".into(), Value::str(&self.tool_version)),
            ("reader".into(), Value::str(&self.reader)),
            ("results".into(), self.results.to_json()),
            ("tests".into(), self.tests.to_json()),
        ];
        if !self.reports.is_empty() {
            kv.push(("reports".into(), Value::strs(&self.reports)));
        }
        if !self.env.is_empty() {
            kv.push(("env".into(), Value::str(&self.env)));
        }
        if !self.evidence.is_empty() {
            kv.push(("evidence".into(), self.evidence.to_json()));
        }
        if !self.sources.is_empty() {
            kv.push(("sources".into(), self.sources.to_json()));
        }
        if !self.links.is_empty() {
            kv.push(("links".into(), Value::Obj(self.links.iter().map(|(k, v)| (k.clone(), Value::strs(v))).collect())));
        }
        if let Some(c) = &self.coverage {
            kv.push(("coverage".into(), c.to_json()));
        }
        if let Some(l) = &self.lint {
            kv.push(("lint".into(), l.to_json()));
        }
        Value::Obj(kv)
    }
}

/// Go の json の項目の引き方（大文字と小文字を区別しない一致も受け付け、後に書いたものが勝つ）。
pub(crate) fn json_field<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    match v {
        Value::Obj(kv) => kv.iter().rev().find(|(k, _)| k == name || k.eq_ignore_ascii_case(name)).map(|(_, v)| v),
        _ => None,
    }
}

impl Receipt {
    /// JSON の値から読む（Go の json.Unmarshal）。
    pub fn from_json(v: &Value) -> Result<Receipt, String> {
        if !matches!(v, Value::Obj(_) | Value::Null) {
            return Err("json: cannot unmarshal into Go value of type attest.Receipt".into());
        }
        let bad = |k: &str| format!("json: cannot unmarshal into Go struct field Receipt.{k}");
        let s = |k: &str| -> Result<String, String> {
            match json_field(v, k) {
                None | Some(Value::Null) => Ok(String::new()),
                Some(Value::Str(x)) => Ok(x.clone()),
                _ => Err(bad(k)),
            }
        };
        let strs = |k: &str| -> Result<Vec<String>, String> {
            match json_field(v, k) {
                None | Some(Value::Null) => Ok(vec![]),
                Some(Value::Arr(a)) => a.iter().map(|x| x.as_str().map(String::from).ok_or_else(|| bad(k))).collect(),
                _ => Err(bad(k)),
            }
        };
        let map = |k: &str| -> Result<BTreeMap<String, String>, String> {
            match json_field(v, k) {
                None | Some(Value::Null) => Ok(BTreeMap::new()),
                Some(Value::Obj(kv)) => kv.iter().map(|(a, b)| b.as_str().map(|x| (a.clone(), x.to_string())).ok_or_else(|| bad(k))).collect(),
                _ => Err(bad(k)),
            }
        };
        let dirty = match json_field(v, "dirty") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            _ => return Err(bad("dirty")),
        };
        let exit_code = match json_field(v, "exit_code") {
            None | Some(Value::Null) => 0,
            Some(Value::Int(i)) => i32::try_from(*i).map_err(|_| bad("exit_code"))?,
            _ => return Err(bad("exit_code")),
        };
        Ok(Receipt {
            format: s("format")?,
            commit: s("commit")?,
            dirty,
            command: strs("command")?,
            exit_code,
            at: s("at")?,
            tool_version: s("tool_version")?,
            reader: s("reader")?,
            results: map("results")?,
            tests: map("tests")?,
            reports: strs("reports")?,
            env: s("env")?,
            evidence: map("evidence")?,
            sources: map("sources")?,
            links: match json_field(v, "links") {
                None | Some(Value::Null) => BTreeMap::new(),
                Some(Value::Obj(kv)) => kv
                    .iter()
                    .map(|(a, b)| match b {
                        Value::Arr(x) => x.iter().map(|n| n.as_str().map(String::from)).collect::<Option<Vec<_>>>().map(|n| (a.clone(), n)).ok_or_else(|| bad("links")),
                        _ => Err(bad("links")),
                    })
                    .collect::<Result<_, _>>()?,
                _ => return Err(bad("links")),
            },
            coverage: json_field(v, "coverage").and_then(Coverage::from_json),
            lint: json_field(v, "lint").and_then(Lint::from_json),
        })
    }
}

impl Receipt {
    /// 受入基準に結び付いたテストの名前と結果。合否・合格の根拠・表示は、すべてこの対応を使う（別の決め方をすると食い違うため）。
    pub fn tests_of(&self, ac: &str) -> Vec<(String, String)> {
        let core = crate::spec::id_core(ac);
        if self.links.is_empty() {
            // 対応を残していない古い受領証：テストの名前で探す（表示の前に fill_links で補えば、コメントの ID も使える）
            return self.tests.iter().filter(|(n, _)| name_has_ac(ac, n)).map(|(n, st)| (n.clone(), st.clone())).collect();
        }
        self.links
            .iter()
            .filter(|(k, _)| crate::spec::id_core(k) == core)
            .flat_map(|(_, names)| names)
            .filter_map(|n| self.tests.get(n).map(|st| (n.clone(), st.clone())))
            .collect()
    }

    /// 受入基準に結び付いたテストが、確かめた実際の値を出力しているか。
    pub fn has_evidence(&self, ac: &str) -> bool {
        self.tests_of(ac).iter().any(|(n, _)| self.evidence.contains_key(n))
    }
}

/// 対応を残していない古い受領証（0.9.14 まで）に、今のテストのコードから読んだ対応を補う。表示のためだけに使う。
pub fn fill_links(rc: &mut Receipt, acs: &[String], refs: &[TestRef]) {
    if !rc.links.is_empty() {
        return;
    }
    let mut out = links(acs, refs, &rc.tests);
    for ac in acs {
        let named: Vec<String> = rc.tests_of(ac).into_iter().map(|(n, _)| n).collect();
        if !named.is_empty() {
            let v = out.entry(ac.clone()).or_default();
            v.extend(named);
            v.sort();
            v.dedup();
        }
    }
    rc.links = out;
}

/// テストの名前が、受入基準の ID を含むか（区切りの記号と大文字・小文字は問わない：AC-0001-01・AC_0001_01・ac000101 など）。
fn name_has_ac(ac: &str, name: &str) -> bool {
    let key: String = crate::spec::id_core(ac).chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    let flat: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    // AC000101 が AC0001010 のような別の ID の頭にならないよう、続く文字が数字なら数えない
    flat.match_indices(&key).any(|(i, _)| !flat[i + key.len()..].starts_with(|c: char| c.is_ascii_digit()))
}

/// 受入基準ごとの、結び付いたテストの名前（結果のあるものだけ）。
pub fn links(acs: &[String], refs: &[TestRef], tests: &BTreeMap<String, String>) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for ac in acs {
        let names: std::collections::BTreeSet<String> = refs.iter().filter(|r| &r.ac == ac).flat_map(|r| lookup_names(tests, r)).collect();
        if !names.is_empty() {
            out.insert(ac.clone(), names.into_iter().collect());
        }
    }
    out
}

/// コード解析が読んだ、テストと受入基準の結び付き。acs は仕様の受入基準の ID。
/// テストは番号だけ（AC-0009-01）で指すので、仕様の ID（キーワード付きなら AC-0009-01-SOCKET）に戻す。
pub fn test_refs(facts: &[crate::fact::Fact], acs: &[String]) -> Vec<TestRef> {
    facts
        .iter()
        .filter(|f| f.kind == "trace" && f.predicate == "tested_by")
        .map(|f| TestRef {
            ac: acs.iter().find(|a| crate::spec::id_core(a) == f.subject).cloned().unwrap_or_else(|| f.subject.clone()),
            test: f.str_value("test").to_string(),
            file: f.str_value("file").to_string(),
        })
        .collect()
}

/// 受入基準に結び付いたテスト。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TestRef {
    pub ac: String,
    /// テスト関数の名前（TypeScript は it・test の題。Rust はクレートの中のテストのパス、例 tests::ac_0001_01_x）
    pub test: String,
    /// テストのファイル（同じ名前のテストが複数あるときの絞り込みに使う）
    pub file: String,
}

/// 結果 a と b が同じ名前のテストのもののとき、残す方：fail > skip > pass。
/// 読む順で変わらないようにし、実行していないものを合格で隠さない。
pub(crate) fn worse<'a>(a: &'a str, b: &'a str) -> &'a str {
    let rank = |s: &str| match s {
        "fail" => 2,
        "skip" => 1,
        _ => 0,
    };
    if rank(b) > rank(a) { b } else { a }
}

/// go test -json の出力で、2 つ以上のパッケージにある名前のテスト。
/// 名前だけでは区別できないので、「パッケージ#名前」で残す（ほかは名前だけ）。
pub(crate) fn go_shared_names(out: &[u8]) -> std::collections::BTreeSet<String> {
    let mut first: BTreeMap<String, String> = BTreeMap::new();
    let mut shared = std::collections::BTreeSet::new();
    for line in out.split(|&c| c == b'\n') {
        let Ok(v) = gojson::parse(String::from_utf8_lossy(line).trim_end_matches('\r')) else { continue };
        let get = |k: &str| json_field(&v, k).and_then(Value::as_str).unwrap_or("").to_string();
        let (test, pkg) = (get("Test"), get("Package"));
        let name = test.split('/').next().unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        if first.entry(name.clone()).or_insert_with(|| pkg.clone()) != &pkg {
            shared.insert(name);
        }
    }
    shared
}

pub(crate) fn go_key(shared: &std::collections::BTreeSet<String>, pkg: &str, name: &str) -> String {
    if shared.contains(name) { format!("{pkg}#{name}") } else { name.to_string() }
}

/// go test -json の出力から、テストの名前ごとの結果を読む。
/// サブテスト（TestX/case）は親の結果に含まれるので、親の名前で見る。
pub fn go_test_json(out: &[u8]) -> BTreeMap<String, String> {
    let shared = go_shared_names(out);
    let mut res: BTreeMap<String, String> = BTreeMap::new();
    for line in out.split(|&c| c == b'\n') {
        let line = String::from_utf8_lossy(line);
        let line = line.strip_suffix('\r').unwrap_or(&line);
        let Ok(v) = gojson::parse(line) else { continue };
        let get = |k: &str| match json_field(&v, k) {
            None | Some(Value::Null) => Some(String::new()),
            Some(Value::Str(s)) => Some(s.clone()),
            _ => None,
        };
        let (Some(action), Some(test)) = (get("Action"), get("Test")) else { continue };
        if !matches!(v, Value::Obj(_)) || test.is_empty() || test.contains('/') {
            continue;
        }
        if matches!(action.as_str(), "pass" | "fail" | "skip") {
            let key = go_key(&shared, &get("Package").unwrap_or_default(), &test);
            let st = worse(res.get(&key).map_or(action.as_str(), String::as_str), &action).to_string();
            res.insert(key, st);
        }
    }
    res
}

/// 受入基準に結び付いたテストの名前 → テストのファイル。
pub fn sources(refs: &[TestRef], tests: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for r in refs.iter().filter(|r| !r.file.is_empty()) {
        for n in lookup_names(tests, r) {
            out.entry(n).or_insert_with(|| r.file.clone());
        }
    }
    out
}

/// テストの結果から受入基準ごとの合否を決める。結び付いたテストが 1 つでも落ちれば fail、
/// 1 つも実行されていなければ not_run（skip だけのときも not_run）。
pub fn results(acs: &[String], refs: &[TestRef], tests: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for ac in acs {
        let mut st = "not_run";
        for r in refs.iter().filter(|r| &r.ac == ac) {
            for g in lookup(tests, r) {
                match g.as_str() {
                    "fail" => st = "fail",
                    "pass" if st != "fail" => st = "pass",
                    _ => {}
                }
            }
        }
        out.insert(ac.clone(), st.to_string());
    }
    out
}

/// 受領証を書き、置き場所（根からの相対パス）を返す。
pub fn save(root: &Path, r: &Receipt) -> Result<String, String> {
    let name = if r.commit.is_empty() { "no-commit" } else { &r.commit };
    let rel = format!("{DIR}/{name}.json");
    let abs = join(root, &rel);
    if let Some(d) = abs.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let mut b = gojson::marshal_indent(&r.to_json());
    b.push('\n');
    std::fs::write(&abs, b).map_err(|e| e.to_string())?;
    Ok(rel)
}

/// 受入基準の ID を並べて返す。
pub fn sorted_keys(m: &BTreeMap<String, String>) -> Vec<String> {
    m.keys().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(ac: &str, test: &str, file: &str) -> TestRef {
        TestRef { ac: ac.into(), test: test.into(), file: file.into() }
    }
    fn acs(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn go_results() {
        let out = br#"{"Action":"run","Test":"TestA"}
{"Action":"pass","Test":"TestA"}
{"Action":"fail","Test":"TestB/sub"}
{"Action":"fail","Test":"TestB"}
{"Action":"skip","Test":"TestC"}
"#;
        let tests = go_test_json(out);
        let got = results(
            &acs(&["AC-0001-01", "AC-0001-02", "AC-0001-03", "AC-0001-04"]),
            &[r("AC-0001-01", "TestA", ""), r("AC-0001-02", "TestA", ""), r("AC-0001-02", "TestB", ""), r("AC-0001-03", "TestC", "")],
            &tests,
        );
        for (k, v) in [("AC-0001-01", "pass"), ("AC-0001-02", "fail"), ("AC-0001-03", "not_run"), ("AC-0001-04", "not_run")] {
            assert_eq!(got[k], v, "{k}");
        }
    }

    // 別のパッケージにある同じ名前のテストは、分けて残す。読む順で結果が変わらない
    #[test]
    fn go_same_name_in_two_packages() {
        let a = r#"{"Action":"output","Package":"ex.com/t/src/a","Test":"TestX","Output":"実際: 1\n"}
{"Action":"pass","Package":"ex.com/t/src/a","Test":"TestX"}"#;
        let b = r#"{"Action":"skip","Package":"ex.com/t/src/b","Test":"TestX"}"#;
        for out in [format!("{a}\n{b}\n"), format!("{b}\n{a}\n")] {
            let tests = go_test_json(out.as_bytes());
            assert_eq!(tests["ex.com/t/src/a#TestX"], "pass");
            assert_eq!(tests["ex.com/t/src/b#TestX"], "skip");
            assert!(evidence_go(out.as_bytes()).contains_key("ex.com/t/src/a#TestX"));
            let got = results(&acs(&["AC-0001-01", "AC-0001-02"]), &[r("AC-0001-01", "TestX", "src/a/a_test.go"), r("AC-0001-02", "TestX", "src/b/b_test.go")], &tests);
            assert_eq!((got["AC-0001-01"].as_str(), got["AC-0001-02"].as_str()), ("pass", "not_run"));
        }
        assert_eq!(worse("pass", "skip"), worse("skip", "pass"));
    }

    /// JUnit の XML：Maven Surefire・Gradle（JUnit 5 の "name()"）・pytest（引数の "[case]"）・jest-junit（"<describe> <title>"）の形を読み、
    /// 受入基準に結び付いたテストの名前と照らし合わせる。
    #[test]
    fn junit_results() {
        let mut tests = BTreeMap::new();
        let files = [
            // Maven Surefire（Java）。同じメソッド名が別のクラスにもある
            r#"<testsuite name="com.shop.ordering.domain.OrderTest">
  <testcase name="placesOrder" classname="com.shop.ordering.domain.OrderTest"/>
  <testcase name="roundsPerLine" classname="com.shop.ordering.domain.OrderTest"><failure message="x"/></testcase>
</testsuite>"#,
            r#"<testsuites><testsuite name="other">
  <testcase name="placesOrder" classname="com.shop.billing.InvoiceTest"><error/></testcase>
  <testcase name="discount()" classname="com.shop.ordering.domain.CouponTest"/>
</testsuite></testsuites>"#,
            // pytest
            r#"<testsuites><testsuite name="pytest">
  <testcase classname="settlement.domain.test_settlement" name="test_floor[case1]"/>
  <testcase classname="settlement.domain.test_settlement" name="test_floor[case2]"/>
  <testcase classname="settlement.domain.test_settlement" name="test_skip"><skipped/></testcase>
</testsuite></testsuites>"#,
            // jest-junit（既定の題は "<describe> <title>"）
            r#"<testsuites><testsuite name="payment">
  <testcase classname="Payment approves total" name="Payment approves total"/>
</testsuite></testsuites>"#,
        ];
        for f in files {
            junit_xml(f.as_bytes(), &mut tests).unwrap();
        }
        let refs = [
            r("AC-0001-01", "placesOrder", "src/java/com/shop/ordering/domain/OrderTest.java"),
            r("AC-0001-02", "roundsPerLine", "src/java/com/shop/ordering/domain/OrderTest.java"),
            r("AC-0001-03", "discount", "src/java/com/shop/ordering/domain/CouponTest.java"),
            r("AC-0001-04", "test_floor", "src/py/settlement/domain/test_settlement.py"),
            r("AC-0001-05", "test_skip", "src/py/settlement/domain/test_settlement.py"),
            r("AC-0001-06", "approves total", "src/ts/payment/domain/payment.test.ts"),
            r("AC-0001-07", "missing", "x.java"),
        ];
        let all = acs(&["AC-0001-01", "AC-0001-02", "AC-0001-03", "AC-0001-04", "AC-0001-05", "AC-0001-06", "AC-0001-07"]);
        let got = results(&all, &refs, &tests);
        for (k, v) in [
            ("AC-0001-01", "pass"), // InvoiceTest の同名のエラーは、ファイル名で外す
            ("AC-0001-02", "fail"),
            ("AC-0001-03", "pass"),
            ("AC-0001-04", "pass"),
            ("AC-0001-05", "not_run"),
            ("AC-0001-06", "pass"),
            ("AC-0001-07", "not_run"),
        ] {
            assert_eq!(got[k], v, "{k}");
        }
        assert!(junit_xml(b"<a><b></a>", &mut tests).is_err());
        assert!(junit_xml(b"", &mut tests).is_err());
    }

    #[test]
    fn receipt_round_trip() {
        let root = std::env::temp_dir().join(format!("sdh-attest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut rc = Receipt {
            format: "sdh/attest@1".into(),
            commit: "abc".into(),
            command: vec!["go".into(), "test".into(), "./...".into()],
            exit_code: 1,
            at: "2026-11-22T15:51:48+09:00".into(),
            tool_version: "0.1.0".into(),
            reader: "go-test-json".into(),
            ..Default::default()
        };
        rc.results.insert("AC-0001-01".into(), "pass".into());
        rc.tests.insert("Test<A>".into(), "pass".into());
        assert_eq!(save(&root, &rc).unwrap(), ".sdh/attest/abc.json");
        let text = std::fs::read_to_string(root.join(".sdh/attest/abc.json")).unwrap();
        assert!(text.contains("\"Test\\u003cA\\u003e\": \"pass\""), "{text}");
        assert!(!text.contains("reports") && !text.contains("\"env\"") && text.ends_with("}\n"));
        assert_eq!(load_receipt(&root, "abc").unwrap(), rc);
        // 動かした環境は、あれば書き、読み戻せる
        rc.env = "linux/x86_64".into();
        save(&root, &rc).unwrap();
        assert_eq!(load_receipt(&root, "abc").unwrap().env, "linux/x86_64");
        let _ = std::fs::remove_dir_all(&root);
    }
}

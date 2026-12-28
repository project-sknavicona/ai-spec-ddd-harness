//! FEAT-0025-ENVIRONMENT の受入テスト：環境契約の書き方・確認の結果の記録・判定・一覧・資料・CI のひな型。
//! 確認した日を決めたいテストは、環境の記録を直接書く。sdh はビルドした実行ファイルを動かす。

mod attesting;
mod asking;
#[cfg(target_os = "linux")]
mod ci;
mod form;
mod keeping;
mod protecting;
mod state;

use sdh::attestation::domain::environment_record::{EnvironmentRecord, RecordedContract, RecordedResult};
use sdh::attestation::domain::outcome::TestOutcome;
use sdh::attestation::infrastructure::environment_files;
use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;
use sdh::foundation::infrastructure::clock;

use crate::support::code_project::{FIELD_FILE, code_project, go};
use crate::support::spec_project::SpecProject;
use crate::support::{Output, Workspace};

const LINUX: &str = ".sdh/env/linux.json";
const WINDOWS: &str = ".sdh/env/windows.json";
/// 記録に書く、確認した日と時刻。
const DAY: &str = "2026-01-10";
const AT: &str = "2026-01-10T10:00:00+09:00";
const TEST: &str = "verify: { by: test }";

/// 環境契約 1 件。前提の文は「<ID> の前提」、使う場面は build。more は、そのほかの項目。
fn item(id: &str, more: &str) -> String {
    let defaults = [("statement", format!("{id} の前提")), ("used_in", "[build]".into()), ("environments", "[linux]".into()), ("breaks", "動かない".into())];
    let defaults: String =
        defaults.iter().filter(|(key, _)| !more.contains(&format!("{key}:"))).map(|(key, value)| format!(", {key}: {value}")).collect();
    format!("  - {{ id: {id}{defaults}{}{more} }}\n", if more.is_empty() { "" } else { ", " })
}

/// Go を読む、コンテキスト a・b の案件。laws は検査範囲の法則、items は環境契約。空なら [] を書く。
fn project_with(laws: &str, items: &[String]) -> SpecProject {
    let p = code_project(laws, &["go"], &["name: a", "name: b"], &[]);
    let list = if items.is_empty() { " []\n".to_string() } else { format!("\n{}", items.concat()) };
    append(p, &format!("environment_contracts:{list}"))
}

fn project(items: &[String]) -> SpecProject {
    project_with("[builtin/*]", items)
}

/// 検査範囲の終わりに足す。
fn append(p: SpecProject, text: &str) -> SpecProject {
    let field = String::from_utf8(p.files().0[FIELD_FILE].clone()).unwrap();
    p.with(FIELD_FILE, &(field + text))
}

/// 名前のテストが、直前のコメントで環境契約を指す Go のテスト。
fn go_tests(tests: &[(&str, &str)]) -> String {
    tests.iter().fold("package domain\n\nimport \"testing\"\n\n".to_string(), |text, (name, id)| text + &format!("// {id}\nfunc {name}(t *testing.T) {{}}\n\n"))
}

const TESTS: &str = "src/a/domain/x_test.go";

/// 案件をフォルダーに書き、テストを置く。
fn placed(items: &[String], tests: &[(&str, &str)]) -> Workspace {
    let w = project(items).on_disk();
    w.write("src/a/domain/x.go", go("domain", &[], "type X struct{}\n")).write(TESTS, go_tests(tests));
    w
}

/// go test -json の出力。
fn go_json(results: &[(&str, &str)]) -> String {
    results.iter().map(|(test, action)| format!("{{\"Action\":\"{action}\",\"Package\":\"m/src/a/domain\",\"Test\":\"{test}\"}}\n")).collect()
}

fn show(name: &str, output: &Output) {
    println!("実際: {name} 終了コード={} 標準出力={:?} 標準エラー={:?}", output.code, output.stdout, output.stderr);
}

/// sdh env attest を実行する。environment は linux。
fn attest(w: &Workspace, args: &[&str]) -> Output {
    let output = w.sdh(&[&["env", "attest", "--environment", "linux"], args].concat());
    show(&format!("env attest {args:?}"), &output);
    output
}

/// テストの結果を出すコマンドを付けて、sdh env attest を実行する。
fn attest_results(w: &Workspace, options: &[&str], results: &[(&str, &str)]) -> Output {
    let place = Workspace::empty();
    place.write("out.json", go_json(results));
    attest(w, &[options, &["--", "cat", place.join("out.json").to_str().unwrap()]].concat())
}

fn saved(w: &Workspace, environment: &str) -> EnvironmentRecord {
    let record = environment_files::load(w.path(), environment).unwrap().unwrap_or_else(|| panic!("{environment} の記録が無い"));
    println!("実際: {environment} の記録={record:#?}");
    record
}

/// 記録の環境契約の結果を「手段 テストの名前 結果 時刻」にしたもの。
fn results(w: &Workspace, id: &str) -> Vec<String> {
    let record = saved(w, "linux");
    let Some(contract) = record.contract(id) else { return vec![] };
    let line = |r: &RecordedResult| {
        [r.method.as_str(), &r.test, r.outcome.as_ref().map_or("", TestOutcome::name), &r.at].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" ")
    };
    contract.results.iter().map(line).collect()
}

fn result(method: &str, test: &str, outcome: &str, at: &str) -> RecordedResult {
    let (test, file) = if test.is_empty() { (String::new(), String::new()) } else { (test.to_string(), TESTS.to_string()) };
    let outcome = (!outcome.is_empty()).then(|| TestOutcome::from_name(outcome));
    RecordedResult { method: method.into(), test, file, outcome, at: at.into(), commit: String::new() }
}

fn recorded(id: &str, results: Vec<RecordedResult>) -> RecordedContract {
    RecordedContract { id: id.into(), statement: format!("{id} の前提"), version: String::new(), results }
}

/// 環境の記録を書く。
fn record(w: &Workspace, environment: &str, contracts: Vec<RecordedContract>) {
    environment_files::save(w.path(), &EnvironmentRecord { environment: environment.into(), contracts }).unwrap();
}

/// sdh check --format json の結果。
struct Checked {
    code: i32,
    json: JsonValue,
}

fn check(w: &Workspace, options: &[&str]) -> Checked {
    let output = w.sdh(&[&["check", "--format", "json"], options].concat());
    show(&format!("check {options:?}"), &output);
    Checked { code: output.code, json: json_read::parse(&output.stdout).expect("JSON ではない") }
}

fn check_on(w: &Workspace, today: &str) -> Checked {
    check(w, &["--today", today])
}

fn text<'a>(json: &'a JsonValue, key: &str) -> &'a str {
    json.get(key).and_then(JsonValue::as_str).unwrap_or_else(|| panic!("{key} が無い"))
}

fn list<'a>(json: &'a JsonValue, key: &str) -> &'a [JsonValue] {
    json.get(key).and_then(JsonValue::as_array).unwrap_or_else(|| panic!("{key} の一覧が無い"))
}

fn texts(json: &JsonValue, key: &str) -> Vec<String> {
    list(json, key).iter().map(|x| x.as_str().unwrap().to_string()).collect()
}

impl Checked {
    fn of(&self, law: &str) -> Vec<&JsonValue> {
        list(&self.json, "findings").iter().filter(|f| text(f, "law") == law).collect()
    }

    /// 法則の指摘のメッセージ。
    fn messages(&self, law: &str) -> Vec<&str> {
        self.of(law).into_iter().map(|f| text(f, "message")).collect()
    }

    fn broken(&self) -> Vec<&str> {
        self.messages("ENV-ASSUMPTION")
    }

    /// 前提と環境契約についての未観測の、what と reason。
    fn unobserved(&self) -> Vec<(&str, &str)> {
        let all = list(&self.json, "unobserved").iter().map(|u| (text(u, "what"), text(u, "reason")));
        all.filter(|(what, _)| what.starts_with("前提") || what.contains("ENV-DECLARED")).collect()
    }

    /// 未観測の理由。無ければ None。
    fn why(&self, id: &str, environment: &str) -> Option<&str> {
        let what = format!("前提 {id}（環境 {environment}）");
        self.unobserved().into_iter().find(|(w, _)| *w == what).map(|(_, reason)| reason)
    }
}

/// 今の、秒までのローカルの時刻。
fn now() -> String {
    clock::rfc3339_of(std::time::SystemTime::now())
}

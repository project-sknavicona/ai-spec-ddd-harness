//! 受領証のテストに使う例の案件。sdh attest と sdh recheck は、コマンドの関数を直接呼ぶ。
//!
//! 受入基準の ID は、このリポジトリのテストの ID と間違えないよう `AC@0001-01` と書く（[`real_ids`] が直す）。

use std::path::PathBuf;
use std::process::{Command, Stdio};

use sdh::attestation::domain::acceptance_id::AcceptanceId;
use sdh::attestation::domain::current_receipt::CurrentReceipt;
use sdh::attestation::domain::outcome::TestOutcome;
use sdh::attestation::domain::receipt::Receipt;
use sdh::attestation::domain::receipt_json;
use sdh::attestation::domain::test_link::TestLink;
use sdh::attestation::infrastructure::receipt_files;
use sdh::attestation::{application, presentation};
use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;
use sdh::json_map;
use sdh::observation::domain::fact::{Evidence, Fact, FactKind, Origin, SourceLocation};

use crate::support::spec_project::real_ids;
use crate::support::{Output, Workspace, strings};

/// コマンドを子プロセスで実行するときに、引数と結び付きを書いたファイルを渡す環境変数。
const CHILD_INPUT: &str = "SDH_TEST_CHILD_INPUT";
/// 子プロセスが、終了コードと出力を書くファイルの名前の後ろ。
const CHILD_OUTPUT: &str = ".out";

/// 受入基準と、それに結び付いたテストを持つ案件。
pub struct ReceiptProject {
    pub workspace: Workspace,
    /// リポジトリの最上位から見た、案件のフォルダー。最上位なら空
    folder: String,
    links: Vec<[String; 3]>,
}

impl ReceiptProject {
    /// 受入基準 ids を持つ案件。すべてコミットしてある。
    pub fn new(ids: &[&str]) -> ReceiptProject {
        ReceiptProject::in_folder("", ids)
    }

    /// リポジトリの中のフォルダー folder（`app/` の形）にある案件。
    pub fn in_folder(folder: &str, ids: &[&str]) -> ReceiptProject {
        let p = ReceiptProject::without_git(folder, ids);
        p.workspace.init_git("dev@example.invalid");
        p.workspace.commit_all("init");
        p
    }

    /// git のリポジトリにしていない案件。
    pub fn without_git(folder: &str, ids: &[&str]) -> ReceiptProject {
        let p = ReceiptProject { workspace: Workspace::empty(), folder: folder.into(), links: vec![] };
        let criteria: String =
            ids.iter().map(|id| format!("  - {{ id: {id}, requirement: REQ-0001-01, given: g, when: w, then: t }}\n")).collect();
        p.write("spec/harness.yaml", "format: sdh/harness@1\n");
        p.write("spec/field.yaml", "format: sdh/field@1\ncontexts: [main]\nlaws: [builtin/*]\n");
        p.write("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - name: main\n");
        p.write(
            "spec/features/FEAT-0001.yaml",
            real_ids(&format!(
                "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - {{ id: REQ-0001-01, ears: e, rationale: r }}\nacceptance:\n{criteria}"
            )),
        );
        p
    }

    /// 受入基準の番号と、コードの中のテストを結び付ける。観測事実 tested_by として sdh attest に渡る。
    pub fn link(mut self, number: &str, test: &str, file: &str) -> ReceiptProject {
        self.links.push([real_ids(number), test.into(), file.into()]);
        self
    }

    /// 案件のルート。
    pub fn root(&self) -> PathBuf {
        self.workspace.join(&self.folder)
    }

    /// 案件の中にファイルを書く。
    pub fn write(&self, rel: &str, content: impl AsRef<[u8]>) {
        self.workspace.write(&format!("{}{rel}", self.folder), content);
    }

    pub fn exists(&self, rel: &str) -> bool {
        self.root().join(rel).exists()
    }

    pub fn commit(&self) -> String {
        self.workspace.commit_all("change")
    }

    pub fn head(&self) -> String {
        self.workspace.git(&["rev-parse", "HEAD"])
    }

    /// 案件の中のファイルを出力するコマンドを付けて、sdh attest を実行する。
    pub fn attest_output(&self, options: &[&str], stdout: &str) -> Output {
        self.workspace.write(".git/stdout.txt", stdout);
        let file = self.workspace.join(".git/stdout.txt");
        self.attest(&[options, &["--", "cat", file.to_str().unwrap()]].concat())
    }

    /// sdh attest を実行する。--root には案件を渡す。
    pub fn attest(&self, args: &[&str]) -> Output {
        run("attest", &self.with_root(args), &self.links)
    }

    /// sdh recheck を実行する。--root には案件を渡す。
    pub fn recheck(&self, args: &[&str]) -> Output {
        run("recheck", &self.with_root(args), &[])
    }

    /// 環境変数を変えた子プロセスで、sdh attest か sdh recheck を実行する。
    pub fn in_child(&self, name: &str, args: &[&str], envs: &[(&str, String)]) -> Output {
        let place = Workspace::empty();
        let links = JsonValue::Array(self.links.iter().map(|link| JsonValue::strs(link)).collect());
        let input = json_map! {"name" => name, "args" => JsonValue::strs(&self.with_root(args)), "links" => links};
        place.write("input", sdh::foundation::domain::json::compact(&input));
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["feat_0010_receipt::project::child_command", "--exact", "--ignored"])
            .env(CHILD_INPUT, place.join("input"))
            .envs(envs.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(status.status.success(), "{}", String::from_utf8_lossy(&status.stdout));
        let output = json_read::parse(&place.read(&format!("input{CHILD_OUTPUT}"))).unwrap();
        let text = |key: &str| output.get(key).and_then(JsonValue::as_str).unwrap().to_string();
        let output = Output { code: text("code").parse().unwrap(), stdout: text("stdout"), stderr: text("stderr") };
        show(name, &output);
        output
    }

    fn with_root(&self, args: &[&str]) -> Vec<String> {
        let root = self.root();
        strings(&[&["--root", root.to_str().unwrap()], args].concat())
    }

    /// 今のコミットの受領証のファイルの中身。
    pub fn receipt_text(&self) -> String {
        let text = self.workspace.read(&format!("{}.sdh/attest/{}.json", self.folder, self.head()));
        println!("実際: 受領証={text}");
        text
    }

    /// 今のコミットの受領証。
    pub fn receipt(&self) -> Receipt {
        receipt_json::read(&self.receipt_text()).unwrap()
    }

    /// 今のコミットの受領証を書く。コミットは、受領証の commit に入る。
    pub fn save_receipt(&self, receipt: Receipt) -> String {
        let commit = self.head();
        receipt_files::save(&self.root(), &Receipt { commit: commit.clone(), ..receipt }).unwrap();
        commit
    }

    /// 今のコミットの受領証の状態。
    pub fn current(&self) -> CurrentReceipt {
        let current = application::receipts::current_receipt(&self.root());
        println!("実際: 状態={:?} 理由={:?}", current.found().map(|f| (&f.commit, f.receipt.dirty)), current.missing().map(|m| m.to_string()));
        current
    }
}

/// テストの結果を持つ受領証。
pub fn receipt_of(command: &[&str], tests: &[(&str, &str)]) -> Receipt {
    Receipt {
        format: "sdh/attest@1".into(),
        command: strings(command),
        tests: tests.iter().map(|(test, outcome)| (test.to_string(), TestOutcome::from_name(outcome))).collect(),
        ..Receipt::default()
    }
}

pub fn id(text: &str) -> AcceptanceId {
    AcceptanceId::new(&real_ids(text))
}

pub fn link(id_of_acceptance: &str, test: &str, file: &str) -> TestLink {
    TestLink { acceptance: id(id_of_acceptance), test: test.into(), file: file.into() }
}

/// テストの名前と結果を、比べやすい形にする。
pub fn shown<'a>(tests: impl IntoIterator<Item = (&'a String, &'a TestOutcome)>) -> Vec<String> {
    let shown: Vec<String> = tests.into_iter().map(|(test, outcome)| format!("{test}={}", outcome.name())).collect();
    println!("実際: tests={shown:?}");
    shown
}

/// 受入基準のテストの結果を、受入基準の順に並べる。
pub fn results(receipt: &Receipt) -> Vec<String> {
    let shown: Vec<String> = receipt.results.iter().map(|(id, result)| format!("{id}={}", result.name())).collect();
    println!("実際: results={shown:?}");
    shown
}

fn run(name: &str, args: &[String], links: &[[String; 3]]) -> Output {
    let (mut out, mut err) = (vec![], vec![]);
    let evidence = Evidence { origin: Origin::Telescope, source: SourceLocation::written("t"), digest: None, observer: "t".into() };
    let fact = |[number, test, file]: &[String; 3]| {
        let value = json_map! {"file" => file.as_str(), "test" => test.as_str()};
        Fact::new(FactKind::Trace, "test", number, "tested_by", value, evidence.clone())
    };
    let code = match name {
        "attest" => presentation::attest::attest_observed(args, "0.9.19", &|_| links.iter().map(fact).collect(), &mut out, &mut err),
        "recheck" => presentation::recheck::recheck(args, &mut out, &mut err),
        _ => panic!("{name} は受領証のコマンドではない"),
    };
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
    let output = Output { code, stdout: text(out), stderr: text(err) };
    show(name, &output);
    output
}

/// 案件のコードを観測して、sdh attest を実行する。
pub fn attest_with_observation(p: &ReceiptProject, args: &[&str]) -> Output {
    let (mut out, mut err) = (vec![], vec![]);
    let code = presentation::attest::attest(&p.with_root(args), "0.9.19", &mut out, &mut err);
    let output = Output { code, stdout: String::from_utf8(out).unwrap(), stderr: String::from_utf8(err).unwrap() };
    show("attest", &output);
    output
}

/// 引数をそのまま渡して、sdh attest を実行する。
pub fn raw_attest(args: &[&str]) -> Output {
    run("attest", &strings(args), &[])
}

fn show(name: &str, output: &Output) {
    println!("実際: {name} 終了コード={} 標準出力={:?} 標準エラー={:?}", output.code, output.stdout, output.stderr);
}

/// [`ReceiptProject::in_child`] が、別のプロセスで実行するテスト。渡されたコマンドを実行し、結果をファイルに書く。
#[test]
#[ignore = "in_child が、環境変数を変えて起動する"]
fn child_command() {
    let Ok(path) = std::env::var(CHILD_INPUT) else { return };
    let input = json_read::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let texts = |value: &JsonValue| -> Vec<String> { value.as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect() };
    let links: Vec<[String; 3]> = input.get("links").unwrap().as_array().unwrap().iter().map(|l| texts(l).try_into().unwrap()).collect();
    let output = run(input.get("name").unwrap().as_str().unwrap(), &texts(input.get("args").unwrap()), &links);
    let value = json_map! {"code" => output.code.to_string(), "stdout" => output.stdout, "stderr" => output.stderr};
    std::fs::write(format!("{path}{CHILD_OUTPUT}"), sdh::foundation::domain::json::compact(&value)).unwrap();
}

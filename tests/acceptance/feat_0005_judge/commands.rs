//! `sdh check` の引数・基点の取り出し・確認の記録と受容。どれも実行ファイルを動かして確かめる。

use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;
use sdh::verdict::domain::confirmed::SignoffKind;

use super::super::support::confirming::{APPROVER, AUTHOR, Confirming, FEATURE, MODEL, full_project};
use super::super::support::spec_project::{HARNESS, SpecProject};
use super::super::support::{Output, Workspace, run_sdh};
use super::{BLURRED_EARS, blurred};

const FIELD_FILE: &str = "spec/field.yaml";
const ACCEPTANCES: &str = "spec/acceptances.yaml";

fn check(w: &Workspace, args: &[&str]) -> Output {
    let output = w.sdh(&[&["check"], args].concat());
    println!("実際: check {args:?} 終了コード={}\n標準出力={}\n標準エラー={}", output.code, output.stdout, output.stderr);
    output
}

fn check_json(w: &Workspace, args: &[&str]) -> JsonValue {
    json_read::parse(&check(w, &[&["--format", "json"], args].concat()).stdout).unwrap()
}

/// 一覧の項目のうち、key の値が value のもの。
fn with_value<'a>(list: &'a JsonValue, key: &str, value: &str) -> Vec<&'a JsonValue> {
    list.as_array().unwrap().iter().filter(|item| item.get(key).and_then(JsonValue::as_str) == Some(value)).collect()
}

/// field の examined と approved。
fn field_state(json: &JsonValue) -> [bool; 2] {
    ["examined", "approved"].map(|key| json.get("field").unwrap().get(key) == Some(&JsonValue::Bool(true)))
}

/// ears の警告の受容 1 件と、警告に当たらない受容 3 件。先頭の期限を until にする。
fn four_waivers(until: &str) -> String {
    let one = |message: &str, until: &str| {
        format!("  - {{ law: SPEC-BLUR, trace: \"{FEATURE}:5\", message: \"{message}\", reason: r, bundle: feature, by: a, at: \"2026-01-01T00:00:00Z\", until: \"{until}\" }}\n")
    };
    let rest: String = ["x", "y", "z"].iter().map(|message| one(message, "")).collect();
    format!("format: sdh/acceptances@1\nacceptances:\n{}{rest}", one(BLURRED_EARS, until))
}

#[test]
fn ac_0005_10_broken_waivers() {
    let run = |waivers: &str| {
        let w = blurred().on_disk();
        w.write(ACCEPTANCES, waivers);
        check_json(&w, &[])
    };
    let accepted = |json: &JsonValue| json.get("findings").unwrap().as_array().unwrap().iter().filter(|f| f.get("accepted").is_some()).count();
    assert_eq!(accepted(&run(&four_waivers("2999-12-31"))), 1);
    let reason = |json: &JsonValue| {
        let unobserved = with_value(json.get("unobserved").unwrap(), "what", ACCEPTANCES);
        assert_eq!((unobserved.len(), accepted(json)), (1, 0));
        unobserved[0].get("reason").unwrap().as_str().unwrap().to_string()
    };
    assert!(reason(&run(&four_waivers("2026-02-30"))).contains("until（2026-02-30）が YYYY-MM-DD の日付ではありません"));
    assert!(reason(&run("acceptances: [\n")).starts_with("spec/acceptances.yaml を読めません: "));
}

/// 今の内容をコミットした案件。
fn committed(project: &SpecProject) -> Workspace {
    let w = project.on_disk();
    w.init_git(AUTHOR).commit_all("base");
    w
}

#[test]
fn ac_0005_18_no_such_base() {
    let w = committed(&blurred());
    let output = check(&w, &["--base", "nosuch"]);
    assert_eq!((output.code, output.stdout.as_str()), (2, ""));
    assert!(output.stderr.starts_with("基点 nosuch を git から取り出せません"));
}

/// 基点に仕様が無い案件を、`sdh check` で調べる。
#[test]
fn ac_0005_19_no_spec_at_the_base_by_command() {
    let w = Workspace::empty();
    w.write("README.md", "x\n").init_git(AUTHOR).commit_all("base");
    for (path, content) in &blurred().files().0 {
        w.write(path, content);
    }
    let json = check_json(&w, &["--base", "HEAD"]);
    let count = |key: &str| json.get("comparison").unwrap().get(key).unwrap().as_array().unwrap().len();
    assert_eq!((count("new"), count("resolved"), count("continued")), (2, 0, 0));
}

/// field の有効な記録のあるコミットを、CRLF で取り出した案件。autocrlf の設定は、まだ書いていない。
fn checked_out_with_crlf() -> Confirming {
    let c = Confirming::new(&full_project());
    c.signed(SignoffKind::Examination, "field", AUTHOR, "2026-01-01T01:00:00Z");
    c.commit_as(AUTHOR);
    c.0.git(&["config", "--unset", "core.autocrlf"]);
    for file in c.0.files() {
        c.0.write(&file, c.0.read(&file).replace('\n', "\r\n"));
    }
    c
}

/// field の examined と、比較の resolved・new・continued にある SIGNOFF-STALE の数。
fn examined_and_stale(output: &Output) -> (bool, [usize; 3]) {
    println!("実際: 標準出力={}\n標準エラー={}", output.stdout, output.stderr);
    let json = json_read::parse(&output.stdout).unwrap();
    let stale = |key: &str| with_value(json.get("comparison").unwrap().get(key).unwrap(), "law", "SIGNOFF-STALE").len();
    (field_state(&json)[0], ["resolved", "new", "continued"].map(stale))
}

const BASE_JSON: [&str; 5] = ["check", "--base", "HEAD", "--format", "json"];

#[test]
fn ac_0005_20_autocrlf_of_the_repository() {
    let c = checked_out_with_crlf();
    c.0.git(&["config", "core.autocrlf", "true"]);
    // Git for Windows は、端末全体の設定（system）でも変換を有効にするので、それも読ませない
    let output = run_sdh(c.0.path(), &BASE_JSON, &[("GIT_CONFIG_GLOBAL", "/dev/null"), ("GIT_CONFIG_NOSYSTEM", "1")]);
    assert_eq!(examined_and_stale(&output), (true, [1, 0, 0]));
}

#[test]
fn ac_0005_21_autocrlf_of_the_user() {
    let c = checked_out_with_crlf();
    let global = Workspace::empty();
    global.write("gitconfig", "[core]\n\tautocrlf = true\n");
    let output = run_sdh(c.0.path(), &BASE_JSON, &[("GIT_CONFIG_GLOBAL", global.join("gitconfig").to_str().unwrap())]);
    assert_eq!(examined_and_stale(&output), (true, [0, 0, 0]));
}

/// --base を省くと、基点は HEAD になる。
#[test]
fn ac_0005_22_default_base() {
    let invariants = "[{ id: INV-0001, statement: s }, { id: INV-0002, statement: s }]";
    let p = SpecProject::new()
        .with(FIELD_FILE, "format: sdh/field@1\ncontexts: [main]\nlaws: [SPEC-ID]\n")
        .with(MODEL, &format!("format: sdh/model@1\ncontext: main\naggregates:\n  - {{ name: Order, root: Order, invariants: {invariants} }}\n"));
    let output = check(&committed(&p), &["--new-only"]);
    assert_eq!(output.stdout, "結果: 合格（pass）\n\n基点 HEAD と比較して：解消 0 件、新規 0 件、継続 2 件\n");
    assert_eq!(output.code, 0);
}

#[test]
fn ac_0005_42_wrong_arguments() {
    let w = SpecProject::new().on_disk();
    for (args, want) in [
        (&["--format", "xml"][..], Some("--format は text・json・sarif のどれかです: xml\n")),
        (&["--today", "3000-1-1"], Some("--today は YYYY-MM-DD の日付です: 3000-1-1\n")),
        (&["--today", "2026-02-30"], Some("--today は YYYY-MM-DD の日付です: 2026-02-30\n")),
        (&["--nosuch"], None),
    ] {
        let output = check(&w, args);
        assert_eq!((output.code, output.stdout.as_str()), (2, ""));
        match want {
            Some(want) => assert_eq!(output.stderr, want),
            None => assert!(output.stderr.starts_with("flag provided but not defined: -nosuch\n")),
        }
    }
}

#[test]
fn ac_0005_43_no_spec() {
    let output = check(&Workspace::empty(), &[]);
    assert_eq!((output.code, output.stdout.as_str()), (2, ""));
    assert_eq!(output.stderr, "spec/ がありません。--root でリポジトリの根を指定してください\n");
}

/// 審査と承認の記録がある案件。
#[test]
fn ac_0005_46_recorded_field() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field", "strategy", "model"]);
    assert_eq!(field_state(&check_json(&c.0, &[])), [true, true]);
    c.0.write(FIELD_FILE, c.0.read(FIELD_FILE) + "# 注釈\n");
    assert_eq!(field_state(&check_json(&c.0, &[])), [false, false]);

    let solo = format!("{HARNESS}review:\n  solo:\n    stages: [model]\n    trusted: [{APPROVER}]\n");
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &solo));
    c.confirmed(&["field", "strategy"]);
    c.signed(SignoffKind::Examination, "model", APPROVER, "2026-01-01T03:00:00Z");
    assert!(!c.exists("spec/approvals/model.yaml"));
    assert_eq!(field_state(&check_json(&c.0, &[])), [true, true]);
}

/// REQ-0005-14-ARGS：基点の誤りは、今の仕様が無いことより先に示す（0.9.19 と同じ順）。
#[test]
fn base_is_checked_before_the_spec() {
    let w = Workspace::empty();
    w.write("README.md", "x\n").init_git(AUTHOR).commit_all("base");
    assert!(check(&w, &["--base", "nosuch"]).stderr.starts_with("基点 nosuch を"));
    assert_eq!(check(&w, &["--base", "HEAD"]).stderr, "spec/ がありません。--root でリポジトリの根を指定してください\n");
}

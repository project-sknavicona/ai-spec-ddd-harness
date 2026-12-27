//! 環境契約の状態と、sdh check の指摘。

use super::*;
use crate::support::spec_project::SpecProject;

const MANUAL: &str = "verify: { by: manual, procedure: 見る }";

fn tested(id: &str, outcome: &str, at: &str) -> RecordedContract {
    recorded(id, vec![result("test", "TestX", outcome, at)])
}

fn written(items: &[String], linux: Vec<RecordedContract>) -> Workspace {
    let w = project(items).on_disk();
    record(&w, "linux", linux);
    w
}

#[test]
fn ac_0025_26_broken() {
    let more = "statement: 前提の文, used_in: [runtime, test], contexts: [a], environments: [linux, windows], breaks: 変更が失われる, verify: { by: test }";
    let w = project(&[item("ENV-0001-A", more)]).on_disk();
    let contract = |outcome| vec![RecordedContract { statement: "前提の文".into(), ..tested("ENV-0001-A", outcome, AT) }];
    record(&w, "linux", contract("pass"));
    record(&w, "windows", contract("fail"));
    let checked = check_on(&w, DAY);
    let broken = checked.of("ENV-ASSUMPTION");
    assert_eq!((checked.code, broken.len(), text(broken[0], "severity")), (1, 1, "error"));
    assert_eq!(
        text(broken[0], "message"),
        "環境 windows で、前提 ENV-0001-A が崩れています：前提の文（使う場面：動作・テスト。崩れたときに起きること：変更が失われる）"
    );
    assert!(text(broken[0], "question").contains("sdh impact ENV-0001-A"));
    let line = w.read(FIELD_FILE).lines().position(|l| l.contains("ENV-0001-A")).unwrap() + 1;
    assert_eq!(texts(broken[0], "trace"), [format!("{FIELD_FILE}:{line}"), WINDOWS.to_string()]);
    assert!(checked.unobserved().is_empty());
}

#[test]
fn ac_0025_27_always() {
    let w = project_with("[LAYER-DIRECTION]", &[item("ENV-0001-A", TEST)]).on_disk();
    record(&w, "linux", vec![tested("ENV-0001-A", "fail", AT)]);
    let checked = check(&w, &[]);
    assert_eq!((checked.code, checked.broken().len()), (1, 1));
}

#[test]
fn ac_0025_28_not_confirmed() {
    let w = written(&[item("ENV-0001-A", &format!("environments: [linux, windows], {TEST}"))], vec![tested("ENV-0001-A", "pass", AT)]);
    let checked = check_on(&w, DAY);
    assert_eq!((checked.code, checked.broken().len(), checked.unobserved().len()), (0, 0, 1));
    assert!(checked.why("ENV-0001-A", "windows").unwrap().starts_with("確認した結果が無い"));
}

#[test]
fn ac_0025_29_changed() {
    let items = [
        item("ENV-0001", &format!("statement: 別の意味の文, {TEST}")),
        item("ENV-0002", &format!("statement: 別の意味の文, {TEST}")),
        "  - id: ENV-0003\n    statement: \"  ENV-0003 の\n      前提 \"\n    used_in: [build]\n    environments: [linux]\n    breaks: b\n    verify: { by: test }\n".to_string(),
    ];
    let w = written(&items, vec![tested("ENV-0001", "pass", AT), tested("ENV-0002", "fail", AT), tested("ENV-0003", "pass", AT)]);
    let checked = check_on(&w, DAY);
    assert!(checked.broken().is_empty());
    for id in ["ENV-0001", "ENV-0002"] {
        assert_eq!(checked.why(id, "linux"), Some("確認した後に、前提の文が書き換わった"));
    }
    assert_eq!(checked.unobserved().len(), 2);
}

/// pass の ENV-0001 と fail の ENV-0002 を、2 つの日で調べる。
fn on_two_days(at: &str, valid: &str, invalid: &str, why: &str) {
    let w = written(&[item("ENV-0001", TEST), item("ENV-0002", TEST)], vec![tested("ENV-0001", "pass", at), tested("ENV-0002", "fail", at)]);
    for (today, is_valid) in [(valid, true), (invalid, false)] {
        let checked = check_on(&w, today);
        assert!(checked.broken().len() == 1 && checked.broken()[0].contains("ENV-0002"));
        assert_eq!(checked.why("ENV-0001", "linux"), (!is_valid).then_some(why), "{today}");
        assert_eq!(checked.unobserved().len(), usize::from(!is_valid));
    }
}

#[test]
fn ac_0025_30_expired() {
    on_two_days("2026-01-01T23:59:59+09:00", "2026-01-31", "2026-02-01", "確認した日（2026-01-01）から 30 日を過ぎた");
}

#[test]
fn ac_0025_31_oldest() {
    let old = "2025-12-01T10:00:00+09:00";
    let items = [item("ENV-0001", TEST), item("ENV-0002", "version: \"2\", verify: { by: version }")];
    let two = recorded("ENV-0001", vec![result("test", "TestX", "pass", old), result("test", "TestY", "pass", AT)]);
    let switched = RecordedContract { version: "2".into(), ..recorded("ENV-0002", vec![result("test", "TestX", "pass", old), result("version", "", "", AT)]) };
    let checked = check_on(&written(&items, vec![two, switched]), DAY);
    assert!(checked.why("ENV-0001", "linux").unwrap().contains("30 日を過ぎた"));
    assert_eq!(checked.unobserved().len(), 1);
}

#[test]
fn ac_0025_32_future() {
    let why = "記録の日付（2026-01-10）が、今日（2026-01-08）より先である。確認した環境の時計を調べる";
    on_two_days(AT, "2026-01-09", "2026-01-08", why);
    // 今日の結果があっても、日付が先すぎる結果を隠さない
    let two = recorded("ENV-0001", vec![result("test", "TestX", "pass", "2026-01-08T10:00:00+09:00"), result("test", "TestY", "pass", AT)]);
    assert_eq!(check_on(&written(&[item("ENV-0001", TEST)], vec![two]), "2026-01-08").why("ENV-0001", "linux"), Some(why));
}

#[test]
fn ac_0025_33_no_today() {
    let items = [item("ENV-0001", TEST), item("ENV-0002", "version: \"2\", verify: { by: version }"), item("ENV-0003", TEST)];
    let differs = RecordedContract { version: "3".into(), ..recorded("ENV-0002", vec![result("version", "", "", AT)]) };
    let checked = check(&written(&items, vec![tested("ENV-0001", "pass", AT), differs, tested("ENV-0003", "fail", AT)]), &[]);
    let age: Vec<_> = checked.unobserved().into_iter().filter(|(what, _)| what.starts_with("前提の古さ")).collect();
    assert_eq!(age, [("前提の古さ（2 件）", "今日の日付（--today）が渡されていないので、確認した結果が古いかを確認していない")]);
    assert!(checked.why("ENV-0002", "linux").is_some());
    assert_eq!(checked.broken().len(), 1);
}

#[test]
fn ac_0025_34_version_diff() {
    let items = [item("ENV-0001", "version: \"2.43\", verify: { by: version }"), item("ENV-0002", "version: \"1\", verify: { by: test }")];
    for (version, why) in [("2.43", None), ("2.43.0", Some("バージョンが、前提の 2.43 ではなく 2.43.0 である"))] {
        let by_version = RecordedContract { version: version.into(), ..recorded("ENV-0001", vec![result("version", "", "", AT)]) };
        let by_test = RecordedContract { version: "9".into(), ..tested("ENV-0002", "pass", AT) };
        let checked = check_on(&written(&items, vec![by_version, by_test]), DAY);
        assert_eq!((checked.code, checked.why("ENV-0001", "linux")), (0, why));
        assert_eq!(checked.unobserved().len(), usize::from(why.is_some()));
    }
}

#[test]
fn ac_0025_35_no_method() {
    let items = [
        item("ENV-0001", "verify: { by: runtime, notice: 起動時に警告する }"),
        item("ENV-0002", "environments: [linux, windows], verify: { by: none, reason: 相手が教えない }"),
        item("ENV-0003", ""),
    ];
    let checked = check_on(&project(&items).on_disk(), DAY);
    assert!(checked.why("ENV-0001", "linux").unwrap().contains("起動時に警告する"));
    assert!(["linux", "windows"].iter().all(|e| checked.why("ENV-0002", e).unwrap().contains("相手が教えない")));
    assert_eq!(checked.why("ENV-0003", "linux"), Some("検証の手段（verify）が書かれていない"));
    assert_eq!(checked.unobserved().len(), 4);
}

#[test]
fn ac_0025_36_unreadable() {
    let w = project(&[item("ENV-0001", &format!("environments: [linux, windows], {TEST}"))]).on_disk();
    record(&w, "windows", vec![tested("ENV-0001", "pass", AT)]);
    w.write(LINUX, "{ \"format\": \"sdh/env");
    let checked = check_on(&w, DAY);
    let why = checked.why("ENV-0001", "linux").unwrap();
    assert!(why.starts_with(&format!("環境の記録 {LINUX} を読めない：")) && why.ends_with("前に崩れていると分かった結果が隠れているおそれがある"));
    assert_eq!((checked.unobserved().len(), checked.broken().len()), (1, 0));
}

#[test]
fn ac_0025_37_removed() {
    let both = item("ENV-0001", &format!("environments: [linux, windows], {TEST}"));
    let other = item("ENV-0002", "environments: [windows], verify: { by: manual, procedure: 見る }");
    for items in [vec![item("ENV-0001", TEST), other.clone()], vec![other.clone()]] {
        let w = project(&items).on_disk();
        record(&w, "windows", vec![tested("ENV-0001", "fail", AT)]);
        let output = w.sdh(&["env", "attest", "--environment", "windows", "--manual", "ENV-0002=pass"]);
        show("env attest", &output);
        assert_eq!(output.code, 0);
        let checked = check(&w, &[]);
        assert!(checked.broken().is_empty() && checked.why("ENV-0001", "windows").is_none());
        assert_eq!(saved(&w, "windows").contract("ENV-0001").unwrap().failed().count(), 1);
        w.write(FIELD_FILE, &project(&[both.clone(), other.clone()]).files().0[FIELD_FILE]);
        assert_eq!(check(&w, &[]).broken().len(), 1);
    }
}

#[test]
fn ac_0025_38_new_only() {
    let w = written(&[item("ENV-0001", TEST)], vec![tested("ENV-0001", "fail", AT)]);
    w.init_git("dev@example.com").commit_all("崩れている");
    let (all, new) = (check(&w, &[]), check(&w, &["--new-only"]));
    assert_eq!((all.code, all.broken().len(), new.code, new.broken().len()), (1, 1, 0, 0));
    record(&w, "linux", vec![tested("ENV-0001", "pass", AT)]);
    w.commit_all("成り立つ");
    record(&w, "linux", vec![tested("ENV-0001", "fail", AT)]);
    let new = check(&w, &["--new-only"]);
    assert_eq!((new.code, new.broken().len()), (1, 1));
}

#[test]
fn ac_0025_39_method_changed() {
    let switch = "検証の手段（verify）をテストか手作業にして確認し直すか、前提の文を書き直しますか";
    let none = "確認した結果が無い（sdh env attest --environment linux で残す）";
    for (verify, question, why) in [
        (MANUAL, "手作業で確認し直し、sdh env attest --environment linux --manual ENV-0001=pass で残しますか", none),
        ("verify: { by: runtime, notice: n }", switch, "実行時にシステムが調べて通知する：n"),
        ("verify: { by: none, reason: r }", switch, "確認する手段が無い：r"),
        ("version: \"2\", verify: { by: version }", switch, none),
        ("", switch, "検証の手段（verify）が書かれていない"),
    ] {
        let w = written(&[item("ENV-0001", verify), item("ENV-0002", verify)], vec![tested("ENV-0001", "fail", AT), tested("ENV-0002", "pass", AT)]);
        let checked = check_on(&w, DAY);
        let broken = checked.of("ENV-ASSUMPTION");
        assert!(broken.len() == 1 && text(broken[0], "message").contains("ENV-0001"));
        assert!(text(broken[0], "question").ends_with(question));
        assert_eq!(text(broken[0], "question").contains("検証の手段（verify）"), verify != MANUAL);
        assert_eq!((checked.unobserved().len(), checked.why("ENV-0002", "linux")), (1, Some(why)));
    }
}

/// os/exec を import するファイルを、パスごとに置く。
fn starting(p: SpecProject, paths: &[&str]) -> Workspace {
    let w = p.on_disk();
    for path in paths {
        w.write(path, go("domain", &["os/exec"], "var _ = exec.Command\n"));
    }
    w
}

#[test]
fn ac_0025_40_undeclared() {
    let contexts = |laws: &str, items: &[String]| {
        let p = code_project(laws, &["go"], &["name: a", "name: b", "name: c"], &[]);
        let w = starting(
            append(p, &format!("environment_contracts:\n{}", items.concat())),
            &["src/a/domain/x.go", "src/a/application/y.go", "src/b/domain/x.go", "src/c/domain/x_test.go"],
        );
        w.write("src/c/domain/x.go", go("domain", &[], "type X struct{}\n"));
        w
    };
    let (b, a) = (item("ENV-0001", "used_in: [runtime], contexts: [b]"), item("ENV-0002", "contexts: [a]"));
    let checked = check(&contexts("[builtin/*]", &[b.clone(), a.clone()]), &[]);
    let found = checked.of("ENV-DECLARED");
    assert_eq!((found.len(), text(found[0], "severity")), (1, "warning"));
    assert!(text(found[0], "message").starts_with("コンテキスト a の Go のコードが os/exec でプロセスを起動しますが、"));
    assert_eq!(texts(found[0], "trace"), ["src/a/application/y.go:3"]);
    assert_eq!(found[0].get("degree").and_then(JsonValue::as_f64), Some(2.0));
    let declared = item("ENV-0003", "used_in: [runtime], contexts: [a]");
    assert!(check(&contexts("[builtin/*]", &[b.clone(), a.clone(), declared]), &[]).of("ENV-DECLARED").is_empty());
    assert!(check(&contexts("[LAYER-DIRECTION]", &[b, a]), &[]).of("ENV-DECLARED").is_empty());
}

#[test]
fn ac_0025_41_no_field() {
    let p = |langs: &[&str]| code_project("[builtin/*]", langs, &["name: a"], &[]);
    let checked = check(&starting(p(&["go"]), &["src/a/domain/x.go"]), &[]);
    assert_eq!((checked.code, checked.messages("ENV-DECLARED").len()), (0, 1));
    let w = p(&["go", "rust", "python"]).on_disk();
    w.write("src/a/domain/x.go", go("domain", &["os"], "var _ = os.Args\n")).write("src/a/domain/x.rs", "use std::process::Command;\n");
    w.write("src/a/domain/x.py", "import subprocess\n");
    let checked = check(&w, &[]);
    assert!(checked.of("ENV-DECLARED").is_empty() && checked.broken().is_empty() && checked.unobserved().is_empty());
}

#[test]
fn ac_0025_42_other_language() {
    let p = code_project("[builtin/*]", &["go", "rust", "python", "cedar"], &["name: a"], &[]);
    // 目視で読む言語も検査していない
    let p = p.replacing(FIELD_FILE, "readers:", "readers:\n    - { lang: kotlin, by: visual, extensions: [.kt] }");
    let checked = check(&append(p, "environment_contracts: []\n").on_disk(), &[]);
    let found: Vec<&str> = checked.unobserved().into_iter().map(|(what, _)| what).collect();
    assert_eq!(found, ["kotlin のコードのプロセスの起動（ENV-DECLARED）", "rust のコードのプロセスの起動（ENV-DECLARED）", "python のコードのプロセスの起動（ENV-DECLARED）"]);
}

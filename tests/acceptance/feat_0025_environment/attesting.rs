//! sdh env attest：結果を受け付ける規則と、終了コード。

use std::time::{Duration, SystemTime};

use sdh::foundation::domain::date::parse_rfc3339;

use super::*;

fn a_and_b() -> [String; 2] {
    [item("ENV-0001-A", TEST), item("ENV-0002-B", TEST)]
}

const MANUAL: &str = "verify: { by: manual, procedure: 見る }";

/// コードの無い、環境契約だけの案件。
fn bare(items: &[String]) -> Workspace {
    placed(items, &[])
}

#[test]
fn ac_0025_10_record() {
    let w = placed(&a_and_b(), &[("TestX", "ENV-0001"), ("TestY", "ENV-0001-A"), ("TestZ", "ENV-0002")]);
    w.init_git("dev@example.com").commit_all("始め");
    let output = attest_results(&w, &[], &[("TestZ", "pass"), ("TestX", "pass"), ("TestY", "pass")]);
    assert_eq!(output.code, 0);
    let json = json_read::parse(&w.read(LINUX)).unwrap();
    assert_eq!((text(&json, "format"), text(&json, "environment")), ("sdh/environment@1", "linux"));
    let contracts = list(&json, "contracts");
    let ids: Vec<(&str, &str)> = contracts.iter().map(|c| (text(c, "id"), text(c, "statement"))).collect();
    println!("実際: contracts={ids:?}");
    assert_eq!(ids, [("ENV-0001-A", "ENV-0001-A の前提"), ("ENV-0002-B", "ENV-0002-B の前提")]);
    assert!(contracts.iter().all(|c| text(c, "version").is_empty()));
    let results = list(&contracts[0], "results");
    assert_eq!(results.iter().map(|r| text(r, "test")).collect::<Vec<_>>(), ["TestX", "TestY"]);
    let head = w.git(&["rev-parse", "HEAD"]);
    for r in results {
        assert_eq!((text(r, "method"), text(r, "file"), text(r, "outcome"), text(r, "commit")), ("test", TESTS, "pass", head.as_str()));
        let at = parse_rfc3339(text(r, "at")).expect("時刻の形");
        assert!((parse_rfc3339(&now()).unwrap() - at).num_seconds() < 600 && !text(r, "at").contains('.'));
        // ローカルの時差で書く
        assert_eq!(at.offset(), parse_rfc3339(&now()).unwrap().offset());
    }
}

#[test]
fn ac_0025_11_fail() {
    let w = placed(&a_and_b(), &[("TestX", "ENV-0001"), ("TestY", "ENV-0001")]);
    let output = attest_results(&w, &[], &[("TestX", "pass"), ("TestY", "fail")]);
    assert_eq!((output.code, results(&w, "ENV-0001").len()), (1, 2));
    assert!(output.stdout.contains("ENV-0001-A") && output.stdout.contains("TestY"));

    let w = placed(&a_and_b(), &[("TestX", "ENV-0001")]);
    assert_eq!(attest(&w, &["--", "sh", "-c", "exit 3"]).code, 1);
    assert!(!w.join(LINUX).exists());

    let w = placed(&a_and_b(), &[("TestX", "ENV-0001")]);
    w.write("out.json", go_json(&[("TestX", "pass"), ("TestOther", "fail")]));
    assert_eq!(attest(&w, &["--", "sh", "-c", "cat out.json; exit 1"]).code, 1);
    assert!(results(&w, "ENV-0001")[0].starts_with("test TestX pass"));
}

#[test]
fn ac_0025_12_old_fail() {
    let w = placed(&a_and_b(), &[("TestY", "ENV-0001"), ("TestZ", "ENV-0002")]);
    record(&w, "linux", vec![recorded("ENV-0001-A", vec![result("test", "TestY", "fail", AT)])]);
    let output = attest_results(&w, &[], &[("TestZ", "pass")]);
    assert_eq!(output.code, 1);
    assert!(output.stdout.contains("ENV-0001-A：崩れている"));
    assert_eq!(results(&w, "ENV-0001"), [format!("test TestY fail {AT}")]);
    assert!(results(&w, "ENV-0002")[0].starts_with("test TestZ pass"));
}

#[test]
fn ac_0025_13_manual() {
    let w = bare(&[item("ENV-0003-M", MANUAL)]);
    assert_eq!(attest(&w, &["--manual", "ENV-0003-M=fail"]).code, 1);
    let first = results(&w, "ENV-0003");
    assert!(first.len() == 1 && first[0].starts_with("manual fail "));
    // 時刻は秒までなので、次の秒まで待つ
    std::thread::sleep(Duration::from_millis(1100));
    assert_eq!(attest(&w, &["--manual", "ENV-0003=pass"]).code, 0);
    let second = results(&w, "ENV-0003");
    assert!(second.len() == 1 && second[0].starts_with("manual pass "));
    assert_ne!(first[0].rsplit(' ').next(), second[0].rsplit(' ').next());
    assert_eq!(saved(&w, "linux").contracts[0].id, "ENV-0003-M");
}

#[test]
fn ac_0025_14_version() {
    let w = placed(&[item("ENV-0004-V", "version: \"2.43\", verify: { by: version }"), item("ENV-0001-A", TEST)], &[("TestX", "ENV-0001")]);
    let version = |id: &str| saved(&w, "linux").contract(id).unwrap().version.clone();
    assert_eq!(attest(&w, &["--version", "ENV-0004-V=2.43.0"]).code, 0);
    assert_eq!(version("ENV-0004-V"), "2.43.0");
    let only = results(&w, "ENV-0004-V");
    assert!(only.len() == 1 && only[0].starts_with("version 2"));
    assert_eq!(attest_results(&w, &["--version", "ENV-0001-A=5.2"], &[("TestX", "pass")]).code, 0);
    assert_eq!(version("ENV-0001-A"), "5.2");
    assert!(results(&w, "ENV-0001")[0].starts_with("test TestX pass"));
    let before = w.read(LINUX);
    let output = attest(&w, &["--version", "ENV-0001-A=9"]);
    assert_eq!((output.code, w.read(LINUX)), (0, before));
    assert!(output.stderr.contains("ENV-0001-A") && output.stderr.contains("その結果と一緒に"));
}

#[test]
fn ac_0025_21_broken_file() {
    let w = placed(&a_and_b(), &[("TestX", "ENV-0001")]);
    let twice = r#"{ "id": "ENV-0001-A", "statement": "s", "results": [] }, { "id": "ENV-0001", "statement": "s", "results": [] }"#;
    for (content, reason) in [
        ("{ \"format\": ", "読めません："),
        ("{ \"format\": \"sdh/environment@9\", \"environment\": \"linux\", \"contracts\": [] }", "format が sdh/environment@1 ではありません"),
        ("{ \"format\": \"sdh/environment@1\", \"environment\": \"windows\", \"contracts\": [] }", "environment が、ファイルの名前と違います"),
        (&format!("{{ \"format\": \"sdh/environment@1\", \"environment\": \"linux\", \"contracts\": [{twice}] }}"), "環境契約 ENV-0001 が 2 件以上あります"),
    ] {
        w.write(LINUX, content);
        let output = attest(&w, &["--", "sh", "-c", "touch ran"]);
        assert_eq!((output.code, w.join("ran").exists(), w.read(LINUX).as_str()), (2, false, content));
        assert!(output.stderr.contains(LINUX) && output.stderr.contains(reason));
    }
}

#[test]
fn ac_0025_22_refuse_name() {
    let w = bare(&[item("ENV-0001-A", "environments: [linux, windows]")]);
    for (options, is_named) in [(&["--environment", "linx"][..], true), (&["--environment", "Linux"], true), (&[], false)] {
        let output = w.sdh(&[&["env", "attest"], options, &["--", "sh", "-c", "touch ran"]].concat());
        show(&format!("env attest {options:?}"), &output);
        assert_eq!((output.code, w.join("ran").exists(), w.join(".sdh/env").exists()), (2, false, false));
        assert!(!is_named || output.stderr.contains("linux・windows"));
    }
}

#[test]
fn ac_0025_23_warn() {
    let items = [
        item("ENV-0001-A", TEST),
        item("ENV-0003-M", MANUAL),
        item("ENV-0005-W", "environments: [windows], verify: { by: test }"),
        item("ENV-0006-N", ""),
    ];
    let tests = [("Test1", "ENV-0001"), ("Test3", "ENV-0003"), ("Test5", "ENV-0005"), ("Test6", "ENV-0006"), ("Test9", "ENV-0099")];
    let w = placed(&items, &tests);
    let output = attest_results(&w, &[], &tests.map(|(name, _)| (name, "pass")));
    assert_eq!(output.code, 0);
    assert_eq!(saved(&w, "linux").contracts.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["ENV-0001-A"]);
    for (id, reason) in [
        ("ENV-0003", "検証の手段が、テストではありません"),
        ("ENV-0005", "環境 linux を environments に挙げていません"),
        ("ENV-0006", "検証の手段が、テストではありません"),
        ("ENV-0099", "にありません"),
    ] {
        let lines: Vec<&str> = output.stderr.lines().filter(|l| l.contains(id)).collect();
        assert!(lines.len() == 1 && lines[0].contains(reason), "{id}");
    }
    assert_eq!(output.stderr.lines().count(), 4);
}

#[test]
fn ac_0025_24_arguments() {
    let w = bare(&[item("ENV-0003-M", MANUAL)]);
    record(&w, "linux", vec![recorded("ENV-0003-M", vec![result("manual", "", "pass", AT)])]);
    let before = w.read(LINUX);
    for args in [&["--manual", "ENV-0003"][..], &["--manual", "ENV-0003=ok"], &["--manual", "ENV-0099=pass"], &["--version", "ENV-0003="], &["--manual", "ENV-0003=pass", "--manual", "ENV-0003-M=fail"], &["--manual", "ENV-0003-Z=pass"], &[]] {
        let output = attest(&w, args);
        assert_eq!((output.code, output.stderr.is_empty()), (2, false), "{args:?}");
    }
    let output = w.sdh(&["env"]);
    show("env", &output);
    assert_eq!((output.code, output.stderr.starts_with("使い方")), (2, true));
    assert_eq!(w.read(LINUX), before);
}

#[test]
fn ac_0025_25_no_result() {
    let w = placed(&[item("ENV-0001-A", TEST)], &[("TestX", "ENV-0001")]);
    let output = attest_results(&w, &[], &[("TestOther", "pass")]);
    assert_eq!((output.code, w.join(LINUX).exists()), (0, false));
    assert!(output.stderr.contains("ENV-0001-A") && output.stderr.contains("結果が出"));
}

#[test]
fn ac_0025_59_mismatch() {
    let unchanged = |w: &Workspace, args: &[&str], id: &str, reason: &str, code: i32| {
        let before = std::fs::read(w.join(LINUX)).ok();
        let output = attest(w, args);
        assert_eq!(output.code, code, "{args:?}");
        assert_eq!(std::fs::read(w.join(LINUX)).ok(), before);
        assert!(output.stderr.lines().count() == 1 && output.stderr.contains(id) && output.stderr.contains(reason));
    };
    let w = bare(&[item("ENV-0001-A", TEST)]);
    record(&w, "linux", vec![recorded("ENV-0001-A", vec![result("test", "TestY", "fail", AT)])]);
    unchanged(&w, &["--manual", "ENV-0001=pass"], "ENV-0001", "手作業ではありません", 1);
    let w = bare(&[item("ENV-0001-A", TEST), item("ENV-0005-W", &format!("environments: [windows], {MANUAL}")), item("ENV-0006-N", "")]);
    for (args, id, reason) in [
        (["--manual", "ENV-0001=pass"], "ENV-0001", "手作業ではありません"),
        (["--manual", "ENV-0005=pass"], "ENV-0005", "environments に挙げていません"),
        (["--manual", "ENV-0006=pass"], "ENV-0006", "手作業ではありません"),
        (["--version", "ENV-0006=1"], "ENV-0006", "バージョンを記録できません"),
    ] {
        unchanged(&w, &args, id, reason, 0);
    }
}

#[test]
fn ac_0025_60_exit_scope() {
    let w = placed(&a_and_b(), &[("TestY", "ENV-0001"), ("TestZ", "ENV-0002")]);
    let old = RecordedContract { statement: "書き直す前の別の文".into(), ..recorded("ENV-0001-A", vec![result("test", "TestY", "fail", AT)]) };
    record(&w, "linux", vec![old]);
    assert_eq!(attest_results(&w, &[], &[("TestZ", "pass")]).code, 0);
    let checked = check_on(&w, DAY);
    assert_eq!(checked.code, 0);
    assert_eq!(checked.why("ENV-0001-A", "linux"), Some("確認した後に、前提の文が書き換わった"));
}

/// 更新時刻が 40 日前の、XTest の pass の XML。
pub fn old_junit(w: &Workspace, class: &str, test: &str) -> String {
    w.write("report.xml", format!("<testsuite><testcase classname=\"{class}\" name=\"{test}\"/></testsuite>\n"));
    // 秒より細かい部分は記録に残らない
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() - 40 * 86400);
    std::fs::File::options().write(true).open(w.join("report.xml")).unwrap().set_modified(at).unwrap();
    chrono::DateTime::<chrono::Utc>::from(at).to_rfc3339()
}

#[test]
fn ac_0025_61_junit() {
    for command in [&[][..], &["--", "true"]] {
        let field = project(&[item("ENV-0001-A", TEST)]).replacing(FIELD_FILE, "lang: go,", "lang: java,");
        let w = field.on_disk();
        w.write("src/a/domain/XTest.java", "package a.domain;\n\nclass XTest {\n  // ENV-0001\n  @Test\n  void link() {}\n}\n");
        let at = old_junit(&w, "a.domain.XTest", "link");
        assert_eq!(attest(&w, &[&["--junit", "report.xml"], command].concat()).code, 0);
        let record = saved(&w, "linux");
        let results = &record.contracts[0].results;
        assert_eq!((results.len(), results[0].outcome.clone()), (1, Some(TestOutcome::Pass)));
        assert_eq!(parse_rfc3339(&results[0].at), parse_rfc3339(&at));
    }
}

/// テストの結果を書くときに --version を渡さなければ、前のバージョンは残さない。指すテストが無いことは、テストを実行したときに示す。
#[test]
fn results_without_a_version_or_a_test() {
    let w = placed(&a_and_b(), &[("TestX", "ENV-0001")]);
    assert_eq!(attest_results(&w, &["--version", "ENV-0001=5"], &[("TestX", "pass")]).code, 0);
    let output = attest_results(&w, &[], &[("TestX", "pass")]);
    assert_eq!(saved(&w, "linux").contracts[0].version, "");
    assert!(output.stderr.lines().count() == 1 && output.stderr.contains("ENV-0002-B を指すテストがありません"));
}

#[test]
fn ac_0025_77_time_numbers() {
    let items = [item("ENV-0X54G1A8-FORK", TEST), item("ENV-0X54G1A9-LINK", "verify: { by: manual, procedure: 見る }")];
    let field = String::from_utf8(project(&items).files().0[FIELD_FILE].clone()).unwrap().replace("lang: go", "lang: rust");
    let w = project(&items).with(FIELD_FILE, &field).on_disk();
    w.write("src/a/domain/x.rs", "#[test]\nfn env_0x54g1a8_fork() {}\n");
    let place = Workspace::empty();
    place.write("out.txt", "running 1 test\ntest env_0x54g1a8_fork ... ok\n\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n");
    let output = attest(&w, &["--manual", "ENV-0X54G1A9=pass", "--", "cat", place.join("out.txt").to_str().unwrap()]);
    assert_eq!(output.code, 0);
    let ids: Vec<(String, usize)> = saved(&w, "linux").contracts.iter().map(|c| (c.id.clone(), c.results.len())).collect();
    assert_eq!(ids, [("ENV-0X54G1A8-FORK".to_string(), 1), ("ENV-0X54G1A9-LINK".to_string(), 1)]);
    let shown = w.sdh(&["env", "list"]);
    show("env list", &shown);
    let held = |id: &str| shown.stdout.lines().any(|line| line.contains(id) && line.contains("成り立っている"));
    assert!(shown.code == 0 && held("ENV-0X54G1A8-FORK") && held("ENV-0X54G1A9-LINK"));
}

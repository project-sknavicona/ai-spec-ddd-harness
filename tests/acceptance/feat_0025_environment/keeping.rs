//! 前の記録を残す規則。

use super::attesting::old_junit;
use super::*;

const VERSION: &str = "version: \"2\", verify: { by: version }";
const MANUAL: &str = "verify: { by: manual, procedure: 見る }";

/// ENV-0001-A の結果が残っている案件。
fn kept(items: &[String], tests: &[&str], results: Vec<RecordedResult>) -> Workspace {
    let linked: Vec<(&str, &str)> = tests.iter().map(|name| (*name, "ENV-0001")).collect();
    let w = placed(items, &linked);
    record(&w, "linux", vec![recorded("ENV-0001-A", results)]);
    w
}

fn one() -> [String; 1] {
    [item("ENV-0001-A", TEST)]
}

fn rewrite(w: &Workspace, items: &[String]) {
    w.write(FIELD_FILE, &project(items).files().0[FIELD_FILE]);
}

#[test]
fn ac_0025_15_partial() {
    let old = || vec![result("test", "TestX", "pass", AT), result("test", "TestY", "fail", AT)];
    for (run, is_broken) in [(&[("TestX", "pass")][..], true), (&[("TestX", "pass"), ("TestY", "skip")], true), (&[("TestY", "pass")], false)] {
        let w = kept(&one(), &["TestX", "TestY"], old());
        assert_eq!(attest_results(&w, &[], run).code, i32::from(is_broken));
        assert_eq!(results(&w, "ENV-0001").contains(&format!("test TestY fail {AT}")), is_broken);
        assert_eq!(check(&w, &[]).broken().len(), usize::from(is_broken));
    }
}

/// go の結果の名前にパッケージが付くかは、同じ名前のテストが別のパッケージにもあるかで変わる。付き方が変わっても、同じテストとして扱う。
#[test]
fn go_tests_are_the_same_with_and_without_the_package() {
    for (old, id) in [("m/src/a/domain#TestX", "ENV-0001"), ("TestX", "ENV-0001")] {
        let w = kept(&one(), &["TestX"], vec![result("test", old, "fail", AT)]);
        w.write("out.log", go_json(&[("TestX", "pass")]) + "{\"Action\":\"pass\",\"Package\":\"m/other\",\"Test\":\"TestX\"}\n");
        let command = if old == "TestX" { "cat out.log" } else { "head -n 1 out.log" };
        assert_eq!(attest(&w, &["--", "sh", "-c", command]).code, 0, "{old}");
        assert_eq!(results(&w, id).len(), 1);
    }
}

#[test]
fn ac_0025_16_unlinked() {
    let w = kept(&one(), &["TestNew"], vec![result("test", "TestOld", "fail", AT)]);
    assert_eq!(attest_results(&w, &[], &[("TestNew", "skip")]).code, 1);
    assert_eq!(results(&w, "ENV-0001"), [format!("test TestOld fail {AT}")]);
    let output = attest_results(&w, &[], &[("TestNew", "pass")]);
    let left = results(&w, "ENV-0001");
    assert!(output.code == 0 && left.len() == 1 && left[0].starts_with("test TestNew pass"));
    assert!(["環境 linux", "ENV-0001-A", "TestOld", "fail"].iter().all(|part| output.stderr.contains(part)));
}

#[test]
fn ac_0025_17_rewritten() {
    let old = || vec![result("test", "TestX", "fail", AT), result("test", "TestY", "fail", AT)];
    let w = kept(&[item("ENV-0001-A", &format!("statement: 別の意味の文, {TEST}"))], &["TestX", "TestY"], old());
    attest_results(&w, &[], &[("TestX", "pass")]);
    let left = results(&w, "ENV-0001");
    assert!(left.len() == 1 && left[0].starts_with("test TestX pass"));
    assert_eq!(saved(&w, "linux").contracts[0].statement, "別の意味の文");

    let folded = "  - id: ENV-0001-A\n    statement: ENV-0001-A の前\n      提\n    used_in: [build]\n    environments: [linux]\n    breaks: b\n    verify: { by: test }\n";
    let w = kept(&[folded.to_string()], &["TestX", "TestY"], old());
    attest_results(&w, &[], &[("TestX", "pass")]);
    assert!(results(&w, "ENV-0001").contains(&format!("test TestY fail {AT}")));
}

#[test]
fn ac_0025_18_method_switch() {
    let w = kept(&[item("ENV-0001-A", VERSION)], &["TestY"], vec![result("test", "TestY", "fail", AT)]);
    assert_eq!(attest(&w, &["--version", "ENV-0001=2"]).code, 1);
    assert!(results(&w, "ENV-0001").contains(&format!("test TestY fail {AT}")));
    assert_eq!(check(&w, &[]).broken().len(), 1);
    rewrite(&w, &[item("ENV-0001-A", MANUAL)]);
    assert_eq!(attest(&w, &["--manual", "ENV-0001=pass"]).code, 0);
    assert!(results(&w, "ENV-0001").iter().all(|r| !r.starts_with("test ")));
    assert!(check(&w, &[]).broken().is_empty());
}

#[test]
fn ac_0025_19_rewrite_version() {
    for (statement, is_kept) in [("別の意味の文", false), ("ENV-0001-A の前提", true)] {
        let w = kept(&[item("ENV-0001-A", &format!("statement: {statement}, {VERSION}"))], &[], vec![result("test", "TestY", "fail", AT)]);
        assert_eq!(attest(&w, &["--version", "ENV-0001=2"]).code, i32::from(is_kept));
        let left = results(&w, "ENV-0001");
        assert_eq!(left.iter().filter(|r| r.starts_with("version ")).count(), 1);
        assert_eq!(left.iter().any(|r| r.starts_with("test TestY fail")), is_kept);
    }
}

#[test]
fn ac_0025_20_keyword() {
    let changed = |id: &str| item(id, &format!("statement: ENV-0001-A の前提, {TEST}"));
    let w = placed(&[changed("ENV-0001-B"), item("ENV-0002", TEST)], &[("TestY", "ENV-0001"), ("TestZ", "ENV-0002")]);
    record(&w, "linux", vec![recorded("ENV-0001-A", vec![result("test", "TestY", "fail", AT)])]);
    let checked = check(&w, &[]);
    assert!(checked.broken().len() == 1 && checked.broken()[0].contains("ENV-0001-B"));
    attest_results(&w, &[], &[("TestZ", "pass")]);
    assert_eq!(saved(&w, "linux").contract("ENV-0001").unwrap().id, "ENV-0001-B");
    assert_eq!(results(&w, "ENV-0001"), [format!("test TestY fail {AT}")]);
}

#[test]
fn ac_0025_63_older_result() {
    let now = now();
    for (method, name, outcome, code) in [("test", "TestX", "fail", 1), ("test", "TestX", "pass", 0), ("test", "TestOld", "fail", 1), ("manual", "", "fail", 1)] {
        let w = kept(&one(), &["TestX"], vec![result(method, name, outcome, &now)]);
        let before = w.read(LINUX);
        old_junit(&w, "m/src/a/domain", "TestX");
        let output = attest(&w, &["--junit", "report.xml"]);
        assert_eq!((output.code, w.read(LINUX)), (code, before), "{method} {name} {outcome}");
        assert!(output.stderr.lines().any(|l| l.contains("ENV-0001-A") && l.contains("TestX") && l.contains("古い")));
    }
}

/// 別のパッケージ・クラスの同じ名前のテストの結果で、確認し直していない fail を消さない。
#[test]
fn results_of_another_package_are_not_used() {
    let event = |package: &str| format!("{{\"Action\":\"pass\",\"Package\":\"{package}\",\"Test\":\"TestX\"}}\n");
    for (go_mod, package, is_used) in [
        (None, "m/src/b/domain", false),
        (Some("module m\n"), "m/src/b/domain", false),
        (Some("module ex.com/m\n"), "ex.com/m/src/a/domain", true),
    ] {
        let w = kept(&one(), &["TestX"], vec![result("test", "TestX", "fail", AT)]);
        if let Some(content) = go_mod {
            w.write("go.mod", content);
        }
        w.write("out.log", event(package));
        let output = attest(&w, &["--", "cat", "out.log"]);
        assert_eq!((output.code, results(&w, "ENV-0001") == [format!("test TestX fail {AT}")]), (i32::from(!is_used), !is_used), "{package}");
    }
    let w = kept(&one(), &["TestX"], vec![result("test", "TestX", "fail", AT)]);
    w.write("report.xml", "<testsuite><testcase classname=\"m/src/b/domain\" name=\"TestX\"/></testsuite>\n");
    assert_eq!(attest(&w, &["--junit", "report.xml"]).code, 1);
}

/// コマンドの実行中に、別の端末で残した結果を消さない。
#[test]
fn results_recorded_during_the_command_are_kept() {
    let w = placed(&[item("ENV-0001-A", TEST), item("ENV-0003-M", MANUAL)], &[("TestX", "ENV-0001")]);
    let place = Workspace::empty();
    let file = EnvironmentRecord { environment: "linux".into(), contracts: vec![recorded("ENV-0003-M", vec![result("manual", "", "fail", AT)])] };
    place.write("linux.json", sdh::attestation::domain::environment_json::write(&file)).write("out.json", go_json(&[("TestX", "pass")]));
    let at = place.path().to_string_lossy();
    let script = format!("mkdir -p .sdh/env && cp '{at}/linux.json' {LINUX} && cat '{at}/out.json'");
    assert_eq!(attest(&w, &["--", "sh", "-c", &script]).code, 1);
    assert_eq!(results(&w, "ENV-0003"), [format!("manual fail {AT}")]);
    assert_eq!(results(&w, "ENV-0001").len(), 1);
    // 読めなくなっていれば、書かない
    assert_eq!(attest(&w, &["--", "sh", "-c", &format!("echo x > {LINUX}")]).code, 2);
    assert_eq!(w.read(LINUX), "x\n");
}

/// コマンドを始める前に書かれた XML の pass で、コマンドの fail を隠さない。
#[test]
fn ac_0025_65_before_command() {
    for class in ["m/src/a/domain", "domain"] {
        let w = placed(&one(), &[("TestX", "ENV-0001")]);
        old_junit(&w, class, "TestX");
        let output = attest_results(&w, &["--junit", "report.xml"], &[("TestX", "fail")]);
        let left = results(&w, "ENV-0001");
        assert!(output.code == 1 && left.len() == 1 && left[0].starts_with("test TestX fail"), "{class}");
        assert!(output.stderr.lines().any(|l| l.contains("ENV-0001-A") && l.contains("TestX") && l.contains("コマンドを始める前に書かれた XML")));
        assert!(!output.stderr.contains("環境の記録にある結果より古い"));
    }
}

/// この実行で置き換わる fail を理由に、ほかのテストの pass を捨てない。
#[test]
fn a_replaced_fail_does_not_reject_other_results() {
    let xml = |test: &str| format!("<testsuite><testcase classname=\"m/src/a/domain\" name=\"{test}\"/></testsuite>\n");
    let w = kept(&one(), &["TestX", "TestY"], vec![result("test", "TestY", "fail", "2026-01-10T01:05:00Z")]);
    for (name, test, minute) in [("x.xml", "TestX", 0), ("y.xml", "TestY", 20)] {
        w.write(name, xml(test));
        let at = sdh::foundation::domain::date::parse_rfc3339(&format!("2026-01-10T01:{minute:02}:00Z")).unwrap();
        std::fs::File::options().write(true).open(w.join(name)).unwrap().set_modified(at.into()).unwrap();
    }
    assert_eq!(attest(&w, &["--junit", "x.xml", "--junit", "y.xml"]).code, 0);
    assert_eq!(results(&w, "ENV-0001").len(), 2);
}

/// 今から days 日後の時刻。負なら前。
fn days_from_now(days: i64) -> String {
    let shift = std::time::Duration::from_secs(days.unsigned_abs() * 86400);
    let now = std::time::SystemTime::now();
    clock::rfc3339_of(if days < 0 { now - shift } else { now + shift })
}

/// ほかの引数の結果だけが出たとき、前の結果を残し、fail と使えない pass は、残したことを示す。
#[test]
fn ac_0025_66_kept_old() {
    let field = project(&one()).replacing(FIELD_FILE, "lang: go,", "lang: python,");
    let w = field.on_disk();
    w.write("src/a/domain/test_x.py", "def test_x(case):\n    \"\"\"ENV-0001\"\"\"\n");
    w.write("report.xml", "<testsuite><testcase classname=\"src.a.domain.test_x\" name=\"test_x[b]\"/></testsuite>\n");
    let unusable = Some("test_x[a] の前の pass（日数を過ぎたか、日付が先すぎる）を残しました");
    for (outcome, days, code, notice) in
        [("fail", -1, 1, Some("test_x[a] の前の fail を残しました")), ("pass", -31, 0, unusable), ("pass", -30, 0, None), ("pass", 2, 0, unusable)]
    {
        let at = days_from_now(days);
        let old = RecordedResult { file: "src/a/domain/test_x.py".into(), ..result("test", "src.a.domain.test_x#test_x[a]", outcome, &at) };
        record(&w, "linux", vec![recorded("ENV-0001-A", vec![old])]);
        let output = attest(&w, &["--junit", "report.xml"]);
        let left = results(&w, "ENV-0001");
        assert_eq!((output.code, left.len()), (code, 2), "{outcome} {days}");
        assert!(left.contains(&format!("test src.a.domain.test_x#test_x[a] {outcome} {at}")));
        assert!(left.iter().any(|line| line.starts_with("test src.a.domain.test_x#test_x[b] pass")));
        assert_eq!(output.stderr.is_empty(), notice.is_none());
        assert!(output.stderr.contains(notice.unwrap_or_default()));
    }
}

#[test]
fn ac_0025_64_other_place() {
    let w = kept(&one(), &["TestX"], vec![result("test", "TestX", "fail", AT)]);
    w.write("go.mod", "module m\n").write("src/b/domain/x_test.go", go_tests(&[("TestX", "別の確認")]));
    let event = |context: &str| format!("{{\"Action\":\"pass\",\"Package\":\"m/src/{context}/domain\",\"Test\":\"TestX\"}}\n");
    w.write("b.log", event("b")).write("both.log", event("a") + &event("b"));
    let output = attest(&w, &["--", "cat", "b.log"]);
    assert_eq!((output.code, results(&w, "ENV-0001")), (1, vec![format!("test TestX fail {AT}")]));
    assert!(output.stderr.lines().any(|l| l.contains("m/src/b/domain#TestX") && l.contains(TESTS)));
    let output = attest(&w, &["--", "cat", "both.log"]);
    let left = results(&w, "ENV-0001");
    assert!(output.code == 0 && left.len() == 1 && left[0].starts_with("test TestX pass"));
    assert_eq!(output.stderr, "");
}

/// go のテストの結果 1 件の JUnit の XML。
fn junit(test: &str, outcome: &str) -> String {
    let inner = if outcome == "fail" { "<failure/>" } else { "" };
    format!("<testsuite><testcase classname=\"m/src/a/domain\" name=\"{test}\">{inner}</testcase></testsuite>\n")
}

fn parse_now(text: &str) -> chrono::DateTime<chrono::FixedOffset> {
    sdh::foundation::domain::date::parse_rfc3339(text).unwrap()
}

/// ファイルの更新時刻を、今から days 日後にする。
fn set_written(w: &Workspace, file: &str, days: i64) {
    let at = parse_now(&days_from_now(days));
    std::fs::File::options().write(true).open(w.join(file)).unwrap().set_modified(at.into()).unwrap();
}

#[test]
fn ac_0025_67_future_record() {
    let future = days_from_now(10);
    let recorded_as = |outcome: &str| {
        let w = kept(&one(), &["TestX"], vec![result("test", "TestX", outcome, &future)]);
        for name in ["pass", "fail"] {
            let file = format!("{name}.xml");
            w.write(&file, junit("TestX", name));
            set_written(&w, &file, -40);
        }
        w
    };
    let start = now();
    // 記録の時刻が、テストを始めた時から days 日ずれた時刻か
    let is_written = |w: &Workspace, outcome: &str, days: i64| {
        let left = results(w, "ENV-0001");
        let at = |text: &str| parse_now(text) - chrono::Duration::days(days);
        let written = left[0].strip_prefix(&format!("test TestX {outcome} "));
        left.len() == 1 && written.is_some_and(|text| (parse_now(&start)..=parse_now(&now())).contains(&at(text)))
    };
    let w = recorded_as("fail");
    for xml in ["pass.xml", "fail.xml"] {
        let output = attest(&w, &["--junit", xml]);
        assert_eq!((output.code, results(&w, "ENV-0001")), (1, vec![format!("test TestX fail {future}")]), "{xml}");
        assert!(output.stderr.contains("環境の記録にある結果より古い"));
    }
    assert_eq!(attest_results(&w, &[], &[("TestX", "pass")]).code, 0);
    assert!(is_written(&w, "pass", 0));
    let w = recorded_as("fail");
    assert_eq!(attest_results(&w, &[], &[("TestX", "fail")]).code, 1);
    assert!(is_written(&w, "fail", 0));

    let w = recorded_as("pass");
    assert_eq!(attest(&w, &["--junit", "fail.xml"]).code, 1);
    assert!(is_written(&w, "fail", -40));
    let w = recorded_as("pass");
    assert_eq!(attest_results(&w, &[], &[("TestX", "fail")]).code, 1);
    assert!(is_written(&w, "fail", 0));
}

/// 更新時刻が先の日付の XML は、いつの結果か分からないので、その pass で fail を消さない。
#[test]
fn junit_from_the_future_does_not_hide_a_fail() {
    let is_told = |output: &Output| output.stderr.lines().any(|l| l.contains("ENV-0001-A") && l.contains("TestX") && l.contains("いつの結果か分かりません"));
    for at in [AT.to_string(), days_from_now(20)] {
        let w = kept(&one(), &["TestX"], vec![result("test", "TestX", "fail", &at)]);
        w.write("report.xml", junit("TestX", "pass"));
        set_written(&w, "report.xml", 10);
        let output = attest(&w, &["--junit", "report.xml"]);
        assert_eq!((output.code, results(&w, "ENV-0001")), (1, vec![format!("test TestX fail {at}")]));
        assert!(is_told(&output));
    }
    let w = placed(&one(), &[("TestX", "ENV-0001")]);
    w.write("report.xml", junit("TestX", "pass"));
    set_written(&w, "report.xml", 10);
    let output = attest_results(&w, &["--junit", "report.xml"], &[("TestX", "fail")]);
    assert!(output.code == 1 && is_told(&output) && results(&w, "ENV-0001")[0].starts_with("test TestX fail"));
}

/// 古い XML を続けて渡しても、それより新しい、指さなくなったテストと前の手段の fail は消えない。
#[test]
fn an_old_fail_does_not_replace_a_newer_fail() {
    let recent = days_from_now(-1);
    for (method, test) in [("test", "TestOld"), ("manual", "")] {
        let w = kept(&one(), &["TestNew"], vec![result(method, test, "fail", &recent)]);
        for (name, outcome, days) in [("1.xml", "fail", -40), ("2.xml", "pass", -39)] {
            w.write(name, junit("TestNew", outcome));
            set_written(&w, name, days);
            assert_eq!(attest(&w, &["--junit", name]).code, 1, "{method} {name}");
            assert!(results(&w, "ENV-0001").iter().any(|line| line.starts_with(method) && line.ends_with(&format!("fail {recent}"))));
        }
        // 確認し直せば、今までどおり削除する
        assert_eq!(attest_results(&w, &[], &[("TestNew", "pass")]).code, 0);
        assert_eq!(results(&w, "ENV-0001").len(), 1);
    }
}

/// サブテストを絞った実行の pass は、コマンドの出力のものも XML のものも記録に入れない。fail は入れる。
#[test]
fn ac_0025_68_subtest() {
    let run = |w: &Workspace, pattern: &str, outcome: &str| {
        w.write("out.log", go_json(&[("TestX/b", outcome), ("TestX", outcome)])).write("new.xml", junit("TestX", outcome));
        attest(w, &["--junit", "report.xml", "--", "sh", "-c", "cp new.xml report.xml && cat out.log", "go", "test", "-run", pattern])
    };
    let is_told = |output: &Output| output.stderr.lines().any(|l| l.contains("ENV-0001-A") && l.contains("TestX") && l.contains("サブテストを絞った実行"));
    for old in ["TestX", "TestOld"] {
        let w = kept(&one(), &["TestX"], vec![result("test", old, "fail", AT)]);
        let output = run(&w, "TestX/b", "pass");
        assert_eq!((output.code, results(&w, "ENV-0001")), (1, vec![format!("test {old} fail {AT}")]));
        assert!(is_told(&output));
        if old == "TestX" {
            assert_eq!(run(&w, "TestX", "pass").code, 0);
            assert!(results(&w, "ENV-0001")[0].starts_with("test TestX pass"));
        }
    }
    let w = placed(&one(), &[("TestX", "ENV-0001")]);
    let output = run(&w, "TestX/b", "pass");
    assert!(output.code == 0 && is_told(&output) && !w.join(LINUX).exists());
    assert_eq!(run(&w, "TestX/b", "fail").code, 1);
    assert!(results(&w, "ENV-0001")[0].starts_with("test TestX fail"));
}

/// 実行中に別の端末が書いた fail は、時計の誤りとみなさず、それより古い pass で消さない。
#[test]
fn ac_0025_69_while_running() {
    let w = placed(&one(), &[("TestX", "ENV-0001")]);
    w.write("new.xml", junit("TestX", "pass"));
    // 別の端末の sdh env attest の代わりに、同じ記録を、XML より後の時刻で書く
    let place = Workspace::empty();
    let file = EnvironmentRecord { environment: "linux".into(), contracts: vec![recorded("ENV-0001-A", vec![result("test", "TestX", "fail", "@AT@")])] };
    place.write("linux.json", sdh::attestation::domain::environment_json::write(&file));
    let script = format!(
        "cat new.xml > report.xml && sleep 2 && mkdir -p .sdh/env && sed \"s/@AT@/$(date -u +%Y-%m-%dT%H:%M:%SZ)/\" '{}/linux.json' > {LINUX} && cp {LINUX} written.json && sleep 2",
        place.path().to_string_lossy()
    );
    let output = attest(&w, &["--junit", "report.xml", "--", "sh", "-c", &script]);
    assert_eq!((output.code, w.read(LINUX)), (1, w.read("written.json")));
    assert!(output.stderr.lines().any(|l| l.contains("ENV-0001-A") && l.contains("環境の記録にある結果より古い")));
}

/// テストのファイルのものと確かめられない結果は使わないが、捨てたことを示す。
#[test]
fn a_result_of_an_unknown_place_is_reported() {
    let w = project(&one()).replacing(FIELD_FILE, "lang: go,", "lang: java,").on_disk();
    w.write("src/a/domain/BaseTest.java", "package a.domain;\n\nclass BaseTest {\n  // ENV-0001\n  @Test\n  void link() {}\n}\n");
    let old = RecordedResult { file: "src/a/domain/BaseTest.java".into(), ..result("test", "a.domain.BaseTest#link", "pass", AT) };
    record(&w, "linux", vec![recorded("ENV-0001-A", vec![old])]);
    w.write("report.xml", "<testsuite><testcase classname=\"a.domain.SubTest\" name=\"link\"><failure/></testcase></testsuite>\n");
    let output = attest(&w, &["--junit", "report.xml"]);
    assert_eq!(results(&w, "ENV-0001").len(), 1);
    assert!(["ENV-0001-A", "a.domain.SubTest#link", "fail", "BaseTest.java"].iter().all(|part| output.stderr.contains(part)));

    let w = kept(&one(), &["TestX"], vec![result("test", "TestX", "fail", AT)]);
    w.write("out.log", "{\"Action\":\"pass\",\"Package\":\"command-line-arguments\",\"Test\":\"TestX\"}\n");
    let output = attest(&w, &["--", "cat", "out.log"]);
    assert!(output.code == 1 && output.stderr.contains("パッケージで指定してください"));
}

/// サブフォルダーに go.mod があれば、そこからのパスでパッケージを決める。
#[test]
fn the_nearest_go_mod_decides_the_package() {
    let w = Workspace::empty();
    w.write("go.mod", "module ex.com/root\n").write("back/go.mod", "module ex.com/back // 説明\n");
    let package = |file: &str| sdh::attestation::infrastructure::go_module::package_of(w.path(), file);
    assert_eq!(package("back/a/x_test.go"), "ex.com/back/a");
    assert_eq!(package("back/x_test.go"), "ex.com/back");
    assert_eq!(package("a/x_test.go"), "ex.com/root/a");
    assert_eq!(sdh::attestation::infrastructure::go_module::package_of(Workspace::empty().path(), "a/x_test.go"), "");
}

/// 同じテストの skip と pass が 2 つの XML にあれば、受領証と同じく skip を優先し、記録に入れない。
#[test]
fn a_skip_in_one_xml_wins_over_a_pass_in_another() {
    let w = kept(&one(), &["TestX"], vec![result("test", "TestX", "fail", AT)]);
    for (name, inner) in [("x.xml", ""), ("y.xml", "<skipped/>")] {
        w.write(name, format!("<testsuite><testcase classname=\"m/src/a/domain\" name=\"TestX\">{inner}</testcase></testsuite>\n"));
    }
    assert_eq!(attest(&w, &["--junit", "*.xml"]).code, 1);
    assert_eq!(results(&w, "ENV-0001"), [format!("test TestX fail {AT}")]);
}

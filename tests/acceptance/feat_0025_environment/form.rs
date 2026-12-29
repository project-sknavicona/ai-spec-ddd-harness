//! 環境契約の書き方と、テストに書いた ID を読むこと。

use sdh::observation::application::observe::observe;
use sdh::observation::domain::fact::Fact;
use sdh::specification::application::load::load;

use super::*;
use crate::support::code_project::go;

/// 仕様の誤りを「法則 メッセージ」にしたもの。
fn found(p: &SpecProject) -> Vec<String> {
    let found: Vec<String> = p.problems().iter().map(|x| format!("{} {} {}", x.law, x.at, x.message)).collect();
    println!("実際: 誤り={found:#?}");
    found
}

/// 環境契約が 1 件だけの案件の誤り。ID の行は、検査範囲の最後の行になる。
fn found_in(item: String) -> Vec<String> {
    found(&project(&[item]))
}

#[test]
fn ac_0025_01_valid() {
    let first = item("ENV-0001-HARDLINK", "used_in: [runtime, build], contexts: [a], environments: [linux, windows], verify: { by: test }");
    assert!(found(&project(&[first, item("ENV-0002", "")])).is_empty());
    assert!(found(&project(&[])).is_empty());
    assert!(found(&code_project("[builtin/*]", &["go"], &["name: a"], &[])).is_empty());
}

#[test]
fn ac_0025_02_missing() {
    let all = [("id", "ENV-0001"), ("statement", "s"), ("breaks", "b"), ("used_in", "[build]"), ("environments", "[linux]")];
    for (missing, _) in all {
        let rest: Vec<String> = all.iter().filter(|(key, _)| *key != missing).map(|(key, value)| format!("{key}: {value}")).collect();
        let found = found_in(format!("  - {{ {} }}\n", rest.join(", ")));
        let schema: Vec<&String> = found.iter().filter(|f| f.starts_with("SPEC-SCHEMA")).collect();
        assert_eq!(schema.len(), 1, "{missing}");
        assert!(schema[0].contains(&format!("必須の項目 \"{missing}\" がありません")));
    }
    for key in ["used_in", "environments"] {
        let found = found_in(item("ENV-0001", &format!("{key}: []")));
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("SPEC-SCHEMA spec/field.yaml:") && found[0].ends_with(&format!(" 環境契約 ENV-0001 の {key} が空です")));
    }
    for more in ["used_in: [runtime]", "used_in: [runtime], contexts: [\"\"]"] {
        let found = found_in(item("ENV-0001", more));
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("SPEC-SCHEMA ") && found[0].ends_with(" 環境契約 ENV-0001 は動作（runtime）で使うので、使うコンテキスト（contexts）が必要です"));
    }
}

#[test]
fn ac_0025_03_values() {
    let found = found_in(item("ENV-01", ""));
    assert!(found.len() == 1 && found[0].starts_with("SPEC-ID ") && found[0].contains("ID \"ENV-01\" の形が違います"));
    for (more, known) in [
        ("used_in: [deploy]", ["runtime", "build", "test", "release"].as_slice()),
        ("verify: { by: guess }", &["test", "manual", "runtime", "version", "none"]),
    ] {
        let found = found_in(item("ENV-0001", more));
        assert!(found.len() == 1 && found[0].starts_with("SPEC-SCHEMA "));
        assert!(known.iter().all(|value| found[0].contains(value)));
    }
    for name in ["Linux", "linux_x64", "", "-linux"] {
        let found = found_in(item("ENV-0001", &format!("environments: [\"{name}\"]")));
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("SPEC-SCHEMA "));
        assert!(found[0].ends_with(&format!(" 環境の名前 \"{name}\" は使えません（英小文字か数字で始め、英小文字・数字・ハイフンで書きます）")));
    }
}

#[test]
fn ac_0025_04_verify() {
    for (verify, more, needed) in [
        ("by: manual", ", procedure: 手順 }", "手順（procedure）"),
        ("by: runtime", ", notice: 警告を出す }", "通知の方法（notice）"),
        ("by: none", ", reason: 理由 }", "理由（reason）"),
        ("by: version", " }, version: \"2\"", "前提のバージョン（version）"),
    ] {
        let found = found_in(item("ENV-0001", &format!("verify: {{ {verify} }}")));
        assert_eq!(found.len(), 1);
        assert!(found[0].starts_with("SPEC-SCHEMA ") && found[0].contains(needed));
        assert!(found_in(item("ENV-0001", &format!("verify: {{ {verify}{more}"))).is_empty());
    }
}

#[test]
fn ac_0025_05_unique() {
    let found = found(&project(&[item("ENV-0001-A", ""), item("ENV-0001-B", ""), item("ENV-0002", "contexts: [zzz]"), item("ENV-0003", "environments: [linux, linux]")]));
    let of = |law: &str, part: &str| found.iter().filter(|f| f.starts_with(law) && f.contains(part)).count();
    assert_eq!(found.len(), 3);
    assert_eq!(of("SPEC-ID ", "ENV-0001"), 1);
    assert_eq!(of("SPEC-ID ", "コンテキスト \"zzz\" は context-map.yaml にありません"), 1);
    assert_eq!(of("SPEC-SCHEMA ", "環境契約 ENV-0003 の environments に、\"linux\" が重複しています"), 1);
}

#[test]
fn ac_0025_06_days() {
    for (whole, want) in [("environment_max_age_days: 14\n", 14), ("", 30)] {
        let w = append(project(&[item("ENV-0001", "max_age_days: 7"), item("ENV-0002", "")]), whole).on_disk();
        let output = w.sdh(&["env", "list", "--format", "json"]);
        let json = json_read::parse(&output.stdout).unwrap();
        let days: Vec<i64> = list(&json, "environment_states").iter().map(|s| s.get("max_age_days").and_then(JsonValue::as_f64).unwrap() as i64).collect();
        println!("実際: max_age_days={days:?}");
        assert_eq!(days, [7, want]);
    }
}

#[test]
fn ac_0025_07_days_range() {
    for (days, is_wrong) in [(0, true), (-1, true), (1, false)] {
        for p in [
            project(&[item("ENV-0001", &format!("max_age_days: {days}"))]),
            append(project(&[item("ENV-0001", "")]), &format!("environment_max_age_days: {days}\n")),
        ] {
            let found = found(&p);
            assert_eq!(found.len(), usize::from(is_wrong), "{days}");
            assert!(found.iter().all(|f| f.starts_with("SPEC-SCHEMA ") && f.contains("1 以上の整数")));
        }
    }
}

#[test]
fn ac_0025_08_refer() {
    let base = || project(&[item("ENV-0001-HARDLINK", "")]);
    let change = |id: &str| {
        base().touching("{ context: a }").with(
            "spec/changes/CHG-0001.yaml",
            &format!("format: sdh/change@1\nid: CHG-0001\ntitle: t\nkind: modify\ncause: learning\naffects: [{id}]\nsources: [\"#1\"]\nreason: r\n"),
        )
    };
    let ids = |p: &SpecProject| found(p).into_iter().filter(|f| f.starts_with("SPEC-ID ")).collect::<Vec<_>>();
    let contracts = |id: &str| base().touching(&format!("{{ context: a, contracts: [{id}] }}"));
    assert!(ids(&contracts("ENV-0001-HARDLINK")).is_empty());
    assert!(ids(&change("ENV-0001-HARDLINK")).is_empty());
    let found = ids(&base().touching("{ context: a, elements: [ENV-0001-HARDLINK] }"));
    assert!(found.len() == 1 && found[0].ends_with(" 環境契約 \"ENV-0001-HARDLINK\" は、touches の contracts に書きます"));
    for (p, id) in [(contracts("ENV-0001"), "ENV-0001"), (contracts("ENV-0009-NONE"), "ENV-0009-NONE"), (change("ENV-0009-NONE"), "ENV-0009-NONE")] {
        let found = ids(&p);
        assert!(found.len() == 1 && found[0].contains(&format!(" 環境契約 \"{id}\" はありません")), "{id}");
    }
}

#[test]
fn ac_0025_09_confirmed() {
    let p = code_project("[builtin/*]", &["go", "rust", "java", "python", "typescript"], &["name: a"], &[]);
    let w = p.on_disk();
    w.write("src/a/domain/x.go", go("domain", &[], "type X struct{}\n"));
    w.write(
        TESTS,
        crate::support::spec_project::real_ids(
            "package domain\n\nimport \"testing\"\n\n// ENV-0001-HARDLINK AC@0001-01\nfunc TestLink(t *testing.T) {}\n\nfunc TestENV_0002_Fork(t *testing.T) {}\n",
        ),
    );
    w.write("src/a/domain/x.rs", "#[test]\nfn env_0003_rust() {}\n");
    w.write("src/a/domain/XTest.java", "package a.domain;\n\nclass XTest {\n  // ENV-0003\n  @Test\n  void java() {}\n}\n");
    w.write("src/a/domain/test_x.py", "def test_python():\n    \"\"\"ENV-0003\"\"\"\n");
    w.write("src/a/domain/x.test.ts", "it('ENV-0003 typescript', () => {});\n");
    let facts = observe(&load(w.path()).unwrap_or_else(|_| panic!("spec/ が無い")), "0.9.19").facts;
    let of = |predicate: &str| facts.iter().filter(|f| f.predicate() == predicate).collect::<Vec<&Fact>>();
    let confirmed: Vec<(&str, &str, &str)> = of("confirmed_by").iter().map(|f| (f.subject(), f.text("lang"), f.text("test"))).collect();
    println!("実際: confirmed_by={confirmed:?}");
    let linked: Vec<_> = confirmed.iter().filter(|(id, ..)| *id != "ENV-0003").copied().collect();
    assert_eq!(linked, [("ENV-0001", "go", "TestLink"), ("ENV-0002", "go", "TestENV_0002_Fork")]);
    let mut langs: Vec<&str> = confirmed.iter().filter(|(id, ..)| *id == "ENV-0003").map(|(_, lang, _)| *lang).collect();
    langs.sort_unstable();
    assert_eq!(langs, ["java", "python", "rust", "typescript"]);
    let keys = |f: &Fact| match f.value() {
        JsonValue::Object(items) => items.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>(),
        _ => vec![],
    };
    assert!(of("confirmed_by").iter().all(|f| f.kind().name() == "trace" && f.axis() == "test" && keys(f) == ["file", "lang", "test"]));
    let tested: Vec<(&str, &str)> = of("tested_by").iter().map(|f| (f.subject(), f.text("test"))).collect();
    println!("実際: tested_by={tested:?}");
    assert_eq!(tested, [(crate::support::spec_project::real_ids("AC@0001-01").as_str(), "TestLink")]);
}

/// テスト 1 つずつの、名前と、読んだ環境契約の番号。
fn read_from_names(files: &[(&str, &str)]) -> Vec<(String, String)> {
    let w = code_project("[builtin/*]", &["go", "rust", "java"], &["name: a"], &[]).on_disk();
    files.iter().for_each(|(path, text)| {
        w.write(path, text);
    });
    let facts = observe(&load(w.path()).unwrap_or_else(|_| panic!("spec/ が無い")), "0.9.19").facts;
    let found = facts.iter().filter(|f| f.predicate() == "confirmed_by").map(|f| (f.text("test").to_string(), f.subject().to_string())).collect();
    println!("実際: {found:?}");
    found
}

#[test]
fn ac_0025_73_time_numbers_in_names() {
    let found = read_from_names(&[
        (TESTS, "package domain\n\nimport \"testing\"\n\nfunc TestENV_0X54G1A8_Fork(t *testing.T) {}\n\nfunc TestENV_0X54G1A9(t *testing.T) {}\n\nfunc TestENV_0x54g1aa_Fork(t *testing.T) {}\n"),
        ("src/a/domain/x.rs", "#[test]\nfn env_0x54g1ab_fork() {}\n"),
        ("src/a/domain/XTest.java", "package a.domain;\n\nclass XTest {\n  // ENV-0X54G1AC-FORK\n  @Test\n  void java() {}\n}\n"),
    ]);
    let ids: Vec<&str> = found.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(ids, ["ENV-0X54G1A8", "ENV-0X54G1A9", "ENV-0X54G1AB", "ENV-0X54G1AC"]);
}

#[test]
fn ac_0025_74_names_of_old_tests() {
    let names = ["env_0001read", "env_0002sha256", "env_00031abc", "env_2ndattempt", "env_0x54g1a8read", "env_0005sha2", "env_0005_sha2"];
    let rust: String = names.iter().map(|name| format!("#[test]\nfn {name}() {{}}\n\n")).collect();
    let java = "package a.domain;\n\nclass XTest {\n  @Test\n  void ENV_0004Sha2() {}\n\n  @Test\n  void ENV_1234AB5CRead() {}\n}\n";
    let found = read_from_names(&[("src/a/domain/x.rs", &rust), ("src/a/domain/XTest.java", java)]);
    let of = |name: &str| found.iter().find(|(test, _)| test == name).map(|(_, id)| id.as_str());
    let want = [Some("ENV-0001"), Some("ENV-0002"), Some("ENV-00031"), None, None, Some("ENV-0005SHA2"), Some("ENV-0005")];
    assert_eq!(names.map(of), want);
    assert_eq!((of("ENV_0004Sha2"), of("ENV_1234AB5CRead")), (Some("ENV-0004"), Some("ENV-1234")));
}

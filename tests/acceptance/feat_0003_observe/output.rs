//! `sdh observe` の出力の形・並び・終了コードと、観測事実の ID。

use sdh::foundation::domain::json_read;
use sdh::observation::domain::fact::{Evidence, Fact, FactKind, Origin, SourceLocation};

use super::observing::{A_AND_B, field, item, observed, project, run, see, telescope};
use crate::support::Workspace;

/// a の domain 層が infrastructure 層に依存する（LAYER-DIRECTION の違反）Java の案件に、目視を 1 件足したもの。
fn with_every_origin() -> Workspace {
    let readers = ["lang: java, by: telescope", "lang: csharp, by: visual, extensions: [.cs]"];
    let files = [
        ("src/a/domain/A.java", "package x.domain;\nimport x.infra.Dao;\nclass A { int n; }\n"),
        ("src/a/infra/Dao.java", "package x.infra;\nclass Dao { int m; }\n"),
        ("src/a/domain/X.cs", "L1\n"),
        (
            ".sdh/visual/v.ndjson",
            // digest は「L1」と改行の sha256
            r#"{"kind":"effect","axis":"data","subject":"S","predicate":"p","content":{"value":"v","evidence":{"origin":"visual","source":"src/a/domain/X.cs:1","digest":"DIGEST"}}}"#,
        ),
    ];
    let w = project(&field(&readers, A_AND_B), &files);
    let digest = sdh::observation::domain::source_digest::SourceDigest::of(b"L1\n");
    let line = w.read(".sdh/visual/v.ndjson").replace("DIGEST", digest.as_str());
    w.write(".sdh/visual/v.ndjson", line);
    w
}

#[test]
fn ac_0003_05_jsonl() {
    let w = Workspace::empty();
    w.write("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - name: a\n");
    let out = run(&w, &["--origin", "spec"]);
    println!("実際: 終了コード={} 標準出力={}", out.code, out.stdout);
    assert_eq!(out.code, 0);
    let want = r#"{"id":"F-edb594d13a7d3b0a","kind":"component","axis":"context","subject":"a","predicate":"is_context","content":{"value":{"context":"a","status":""},"evidence":{"origin":"spec","source":"spec/strategic/context-map.yaml:3","observer":"sdh-spec@0.9.19"}}}"#;
    assert!(out.stdout.lines().any(|line| line == want));
}

#[test]
fn ac_0003_06_origin() {
    let w = with_every_origin();
    let all = observed(&w, &[]);
    let mut total = 0;
    for origin in ["spec", "telescope", "visual"] {
        let only = observed(&w, &["--origin", origin]);
        println!("実際: {origin}={} 行", only.rows.len());
        assert!(!only.rows.is_empty() && only.rows.iter().all(|row| item(row, "origin") == origin));
        total += only.rows.len();
    }
    println!("実際: 全部={} 行", all.rows.len());
    assert_eq!(all.rows.len(), total);
    assert_eq!(observed(&w, &["--origin", "other"]).output.stdout, "");
    // 違反（domain から infrastructure への依存）はあるが、法則の名前は出ない
    all.expect("depends_on", "from_layer to_layer", &["domain infrastructure"]);
    assert!(!all.output.stdout.contains("LAYER-DIRECTION"));
}

#[test]
fn ac_0003_07_errors() {
    let out = run(&Workspace::empty(), &[]);
    println!("実際: spec/ が無い={out:?}");
    assert_eq!((out.code, out.stdout.as_str()), (2, ""));
    assert_eq!(out.stderr, "spec/ がありません。--root でリポジトリの根を指定してください\n");
    let out = run(&project(&field(&["lang: java, by: nobody"], A_AND_B), &[]), &[]);
    println!("実際: 形の誤り={out:?}");
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains(r#""predicate":"is_context""#));
    assert_eq!(out.stderr, "仕様の形の問題が 1 件あります（sdh check で見られます）。読めた範囲の観測事実を出します\n");
}

#[test]
fn ac_0003_08_sort() {
    let w = with_every_origin();
    let (first, second) = (observed(&w, &[]), observed(&w, &[]));
    assert_eq!(first.output.stdout, second.output.stdout);
    let keys: Vec<[String; 4]> = first.rows.iter().map(|row| ["kind", "subject", "predicate", "id"].map(|key| item(row, key))).collect();
    println!("実際: 並び={keys:?}");
    assert!(keys.len() >= 10 && keys.is_sorted());
}

#[test]
fn ac_0003_12_move() {
    let mut digests = vec![];
    for (source, line) in [("package p;\nclass A {}\n", 2), ("package p;\n\n\n\nclass A {}\n", 5)] {
        let o = see("java", &[("src/a/domain/A.java", source)]);
        o.expect("declares_type", "id source", &[&format!("F-ed389804e87c4674 src/a/domain/A.java:{line}")]);
        o.expect("declares_record", "id source", &[&format!("F-379c6fea3bfe5437 src/a/domain/A.java:{line}")]);
        o.expect("is_unit", "id source", &["F-bc05da50da28366a src/a/domain/A.java:1"]);
        digests.push(o.list("declares_type", "digest"));
    }
    assert_ne!(digests[0], digests[1]);
}

#[test]
fn ac_0003_13_escape() {
    let value = json_read::parse(r#"{"layer":"domain","b":"<x>&","context":"a","a":1}"#).unwrap();
    let evidence = Evidence { origin: Origin::Visual, source: SourceLocation::written("x:1"), digest: None, observer: String::new() };
    let fact = Fact::new(FactKind::Effect, "data", "X", "writes", value, evidence);
    println!("実際: ID={}", fact.id().as_str());
    assert_eq!(fact.id().as_str(), "F-ec03a6680a3b2e48");
}

#[test]
fn ac_0003_14_same_content() {
    let o = see(
        "go",
        &[
            ("go.mod", "module example.com/s\n"),
            ("src/a/domain/o.go", "package domain\n\n\n\n\nimport \"example.com/s/src/b/domain\"\n"),
            ("src/a/domain/q.go", "package domain\n\nimport \"example.com/s/src/b/domain\"\n"),
            ("src/b/domain/p.go", "package domain\n"),
        ],
    );
    let want = ["src/a/domain/o.go:6", "src/a/domain/q.go:3"].map(|at| format!("src/a/domain src/b/domain F-842e581c58d0cd9a {at}"));
    o.expect("depends_on", "subject target id source", &[&want[0], &want[1]]);
}

#[test]
fn ac_0003_60_one_depends() {
    let w = project(
        &field(&["lang: java, by: telescope"], A_AND_B),
        &[
            ("src/a/domain/A.java", "package a;\nimport x.infra.Dao;\nimport a.B;\nclass A {}\n"),
            ("src/a/domain/B.java", "package a;\nimport x.infra.Dao;\nclass B {}\n"),
            ("src/a/infra/Dao.java", "package x.infra;\nclass Dao {}\n"),
        ],
    );
    telescope(&w).expect("depends_on", "subject target source id", &["src/a/domain src/a/infra src/a/domain/A.java:2 F-79ce0b7626e1344b"]);
}

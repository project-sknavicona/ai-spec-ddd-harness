//! AI レビューの記録。

use sdh::foundation::domain::digest::Sha1Hasher;
use sdh::verdict::domain::confirmed::SignoffKind;

use super::solo::SOLO;
use crate::support::Output;
use crate::support::confirming::*;

const RECORD: &str = "spec/reviews/model.yaml";

/// 結果のファイルの中身を渡して記録する。
fn record(c: &Confirming, name: &str, input: &str) -> Output {
    c.0.write(".git/input.yaml", input);
    c.run(AUTHOR, &["review", "--from", c.0.join(".git/input.yaml").to_str().unwrap(), name], "")
}

#[test]
fn ac_0012_44_review() {
    let c = Confirming::new(&full_project().with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Loan", "")));
    let required: [(&str, &[&str]); 4] = [
        ("model", &["spec-reviewer", "domain-reviewer", "flow-reviewer"]),
        ("feature", &["spec-reviewer", "domain-reviewer"]),
        ("verify", &["code-reviewer", "domain-reviewer"]),
        ("change:CHG-0001", &["spec-reviewer"]),
    ];
    for (name, reviewers) in required {
        let input = |skipped: &str| {
            // 必要でないレビュアーの結果は、あってもなくてもよい
            let given = reviewers.iter().filter(|r| **r != skipped).chain(&["ui-reviewer"]);
            format!("reviews:\n{}", given.map(|r| format!("  - {{ reviewer: {r}, findings: [] }}\n")).collect::<String>())
        };
        assert_eq!(record(&c, name, &input("")).code, 0);
        let before = c.records();
        for skipped in reviewers {
            let output = record(&c, name, &input(skipped));
            assert_eq!(output.code, 2);
            assert!(output.stderr.contains(&format!("{skipped} の結果がありません（指摘が無いときも、findings: [] として書きます）")));
            assert_eq!(c.records(), before);
        }
    }
}

#[test]
fn ac_0012_45_review() {
    let c = Confirming::new(&full_project());
    for finding in [
        "{ summary: s, resolution: fixed }",
        "{ level: Low, basis: confirmed, summary: \"\", resolution: open }",
        "{ level: Low, basis: confirmed, summary: s, resolution: declined }",
        "{ level: Low, basis: confirmed, summary: s, resolution: false_positive, reason: \" \" }",
    ] {
        let output = record(&c, "model", &review_input("model", finding));
        assert_eq!(output.code, 2);
        assert_eq!(output.stderr.contains("直さない指摘には、reason（理由）が要ります"), finding.contains("declined") || finding.contains("false_positive"));
    }
    let nameless = review_input("model", "") + "  - { reviewer: \"\", findings: [] }\n";
    assert_eq!(record(&c, "model", &nameless).code, 2);
    assert_eq!(c.records(), []);
}

#[test]
fn ac_0012_46_review() {
    let c = Confirming::new(&full_project());
    let findings = "{ level: Low, basis: confirmed, reason: 意図どおり, resolution: declined, at: \"spec/field.yaml:1\", summary: 広い }, { level: Low, basis: confirmed, summary: 曖昧, resolution: open }";
    let output = c.reviewed("model", findings);
    let saved = c.0.read(RECORD);
    println!("実際: 記録={saved}");
    assert_eq!(top_keys(&saved), ["format", "bundle", "round", "at", "tool_version", "files", "reviews"]);
    assert!(saved.starts_with("format: sdh/review@1\nbundle: model\nround: 1\n"));
    let squeezed: Vec<&str> = saved.split_once("reviews:\n").unwrap().1.lines().map(str::trim).collect();
    let want = [
        "- reviewer: spec-reviewer",
        "findings:",
        "- summary: 広い",
        "at: spec/field.yaml:1",
        "level: Low",
        "basis: confirmed",
        "resolution: declined",
        "reason: 意図どおり",
        "- summary: 曖昧",
        "level: Low",
        "basis: confirmed",
        "resolution: open",
        "- reviewer: domain-reviewer",
        "findings: []",
        "- reviewer: flow-reviewer",
        "findings: []",
    ];
    assert_eq!(squeezed, want);
    let unfinished = output.stdout.lines().find(|line| line.contains("[未了]")).expect("[未了] の行が無い");
    assert!(unfinished.contains("対処していない AI レビューの指摘が 1 件あります"));
    assert_eq!(output.code, 1);
    let clean = c.reviewed("model", "");
    assert!(clean.code == 0 && clean.stdout.contains("model の AI レビューの記録に問題はありません"));
}

#[test]
fn ac_0012_47_review() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field", "strategy"]);
    let review = || {
        c.reviewed("model", "");
        let round = c.files().review(&bundle("model")).unwrap().unwrap().round;
        println!("実際: round={round}");
        round
    };
    assert_eq!(review(), 1);
    assert_eq!(review(), 1);
    c.commit(MODEL, &(c.0.read(MODEL) + "# 1\n"));
    assert_eq!(review(), 2);
    c.signed(SignoffKind::Approval, "model", APPROVER, "2026-01-02T00:00:00Z");
    c.commit(MODEL, &(c.0.read(MODEL) + "# 2\n"));
    assert_eq!(review(), 1);
}

#[test]
fn ac_0012_48_review() {
    let c = Confirming::new(&full_project());
    c.reviewed("model", "");
    c.0.write(MODEL, c.0.read(MODEL) + "# 変更\n");
    let before = c.records();
    let changed = c.run(AUTHOR, &["review", "model"], "");
    assert_eq!(changed.code, 1);
    assert!(changed.stdout.contains("AI レビューの後に、内容が変わっています。レビューし直して、記録し直してください"));
    let missing = c.run(AUTHOR, &["review", "feature"], "");
    assert_eq!(missing.code, 1);
    assert!(missing.stdout.contains("AI レビューの記録がありません"));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0012_49_review() {
    let project = full_project()
        .replacing("spec/field.yaml", "include: [src/**]", "include: [\"*.rs\"]")
        .with(".gitignore", "c.rs\n")
        .with("a.rs", "fn a() {}\n")
        .with("b.rs", "fn b() {}\n")
        .with("c.rs", "fn c() {}\n");
    let c = Confirming::new(&project);
    c.reviewed("verify", "");
    let files = c.files().review(&bundle("verify")).unwrap().unwrap().files;
    println!("実際: files={files:?}");
    let blob = |file: &str| c.0.git(&["hash-object", file]);
    let mut hasher = Sha1Hasher::new();
    hasher.update(format!("a.rs\0{}\nb.rs\0{}\n", blob("a.rs"), blob("b.rs")).as_bytes());
    assert_eq!(files.iter().find(|f| f.path == "code#field").expect("code#field が無い").blob, hasher.finish());
    c.0.write("c.rs", "fn changed() {}\n");
    assert_eq!(c.run(AUTHOR, &["review", "verify"], "").code, 0);
    c.0.write("a.rs", "fn changed() {}\n");
    let changed = c.run(AUTHOR, &["review", "verify"], "");
    assert!(changed.code == 1 && changed.stdout.contains("AI レビューの後に、内容が変わっています"));
}

#[test]
fn ac_0012_50_review() {
    let c = Confirming::new(&full_project());
    for name in ["field", "strategy"] {
        let output = c.run(AUTHOR, &["review", name], "");
        assert!(output.code == 2 && output.stderr.contains("AI レビューの記録は要りません"));
    }
}

#[test]
fn ac_0012_79_review() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &SOLO.replace("[model, feature, verify, change]", "[feature]")));
    c.reviewed("model", "");
    let output = c.run(AUTHOR, &["review", "model"], "");
    assert_eq!(output.code, 0);
    assert!(output.stdout.contains("model は、一人では通せません（書いた人以外の承認が要る）"));
    assert!(output.stdout.contains("工程 model が、一人で通してよい工程（review.solo.stages）に入っていない"));
}

#[test]
fn ac_0012_89_level() {
    let c = Confirming::new(&full_project());
    let levels = "Critical・High・Medium・Low・None";
    for (finding, wanted) in [
        ("{ summary: s, basis: confirmed, resolution: open }", levels),
        ("{ summary: s, level: Big, basis: confirmed, resolution: open }", levels),
        ("{ summary: s, level: Low, resolution: open }", "confirmed か logical"),
        ("{ summary: s, level: Low, basis: guess, resolution: open }", "confirmed か logical"),
    ] {
        let output = record(&c, "model", &review_input("model", finding));
        println!("実際: {finding} 終了コード={} {}", output.code, output.stderr);
        assert_eq!(output.code, 2);
        assert!(output.stderr.contains(wanted));
    }
    assert_eq!(c.records(), []);

    // level と basis の無い以前の記録
    c.reviewed("model", "{ summary: s, level: Low, basis: confirmed, resolution: declined, reason: r }");
    let judged = || {
        let root = c.0.path().to_str().unwrap();
        ["check", "status"].map(|command| {
            let output = crate::support::enter(&[command, "--root", root], "");
            println!("実際: sdh {command}\n{}{}", output.stdout, output.stderr);
            (output.code, output.stdout.contains("Medium"), output.stderr)
        })
    };
    let with_level = judged();
    let findings = || c.files().review(&bundle("model")).expect("記録が読める").expect("記録がある").reviews.iter().map(|r| r.findings.len()).sum::<usize>();
    let old = c.0.read(RECORD).lines().filter(|l| !["level:", "basis:"].iter().any(|k| l.trim().starts_with(k))).collect::<Vec<_>>().join("\n");
    c.0.write(RECORD, old + "\n");
    assert_eq!(judged(), with_level);
    println!("実際: 指摘の件数={}", findings());
    assert_eq!(findings(), 1);
}

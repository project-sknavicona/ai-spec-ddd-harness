//! 人の端末・確認の種類・書いた人・残っているエラーの検査。

use std::cell::Cell;
use std::ffi::OsString;

use sdh::confirmation::infrastructure::human_terminal::{NOT_HUMAN, decide};
use sdh::confirmation::application::judging::Judging;
use sdh::verdict::domain::confirmed::SignoffKind;
use sdh::verdict::domain::finding::Severity;

use super::solo::SOLO;
use crate::support::confirming::*;
use crate::support::run_sdh;
use crate::support::spec_project::SpecProject;

const NOT_HUMAN_TEXT: &str =
    "審査・承認・受容は、人の端末からしかできません（標準入力が端末でない、または Claude Code の中で動いている）";

/// 端末かの確認が拒否したときの、コマンドの結果を調べる。
fn is_refused(decided: Result<(), String>, args: &[&str]) {
    println!("実際: 端末かの確認={decided:?}");
    assert_eq!(decided, Err(NOT_HUMAN_TEXT.to_string()));
    let c = Confirming::new(&full_project());
    let refused = c.run_where(APPROVER, args, &reasons(), &|| decided.clone());
    assert_eq!((refused.code, refused.stderr), (2, format!("{NOT_HUMAN_TEXT}\n")));
    assert_eq!(c.records(), []);
}

#[test]
fn ac_0012_15_terminal() {
    assert_eq!(NOT_HUMAN, NOT_HUMAN_TEXT);
    for name in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"] {
        let only = |value: &'static str| move |asked: &str| (asked == name).then(|| OsString::from(value));
        println!("実際: 値のある環境変数={name}");
        is_refused(decide(&only("1"), true), &["examine", "field"]);
        assert_eq!(decide(&only(""), true), Ok(()));
    }
}

#[test]
fn ac_0012_16_terminal() {
    is_refused(decide(&|_| None, false), &["approve", "model", "-y"]);
}

#[test]
fn ac_0012_87_help() {
    let c = Confirming::new(&full_project());
    let spec = || -> Vec<_> { c.0.files().into_iter().filter(|f| f.starts_with("spec/")).map(|f| (c.0.read(&f), f)).collect() };
    let before = spec();
    assert!(!before.is_empty());
    for name in ["examine", "approve", "accept", "restart", "undo", "delegate"] {
        for option in ["--help", "-h"] {
            let output = run_sdh(c.0.path(), &[name, option], &[("CLAUDECODE", "1")]);
            println!("実際: sdh {name} {option} 終了コード={}\n{}{}", output.code, output.stdout, output.stderr);
            assert_eq!((output.code, output.stderr.lines().next()), (2, Some(format!("Usage of {name}:").as_str())), "{name} {option}");
            assert!(!(output.stdout + &output.stderr).contains(NOT_HUMAN_TEXT), "{name} {option}");
        }
    }
    assert_eq!(spec(), before);
    assert_eq!(c.records(), []);
}

/// sdh status は、gate のテストで確かめる。
#[test]
fn ac_0012_17_terminal() {
    let c = Confirming::new(&full_project());
    let asked = Cell::new(0);
    let refuse = || {
        asked.set(asked.get() + 1);
        Err(NOT_HUMAN_TEXT.to_string())
    };
    c.0.write("votes.yaml", votes(3));
    let votes = c.0.join("votes.yaml");
    for args in [&["review", "model"][..], &["resolve", "field"], &["panel", "--from", votes.to_str().unwrap(), "field"]] {
        let output = c.run_where(AUTHOR, args, "", &refuse);
        assert!(!(output.stdout + &output.stderr).contains(NOT_HUMAN_TEXT));
    }
    println!("実際: 端末かを尋ねた回数={}", asked.get());
    assert_eq!(asked.get(), 0);
}

#[test]
fn ac_0012_18_method() {
    let c = Confirming::new(&full_project());
    let field = c.run(APPROVER, &["approve", "field"], "y\n");
    assert_eq!((field.code, field.stderr.trim_end()), (2, "工程成果物 field は審査で確認します（sdh examine field）"));
    let model = c.run(AUTHOR, &["examine", "model"], "y\n");
    assert_eq!((model.code, model.stderr.trim_end()), (2, "工程成果物 model は承認で確認します（sdh approve model）"));
}

#[test]
fn ac_0012_19_method() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field"]);
    let before = c.records();
    let again = c.run(AUTHOR, &["examine", "field", "-y"], "");
    assert_eq!(again.code, 1);
    assert!(again.stderr.contains("記録の後に内容が変わっていないので、確認し直すことはありません（sdh status）"));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0012_20_method() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", SOLO));
    c.confirmed(&["field", "strategy"]);
    assert_eq!(c.reviewed("model", "").code, 0);
    assert_eq!(c.run(AUTHOR, &["examine", "model", "-y"], "").code, 0);
    assert_eq!(c.state("model").kind, SignoffKind::Examination);
    assert_eq!(c.run(APPROVER, &["approve", "model", "-y"], "").code, 0);
    assert!(c.exists("spec/approvals/model.yaml"));
}

#[test]
fn ac_0012_21_method() {
    let c = Confirming::new(&full_project());
    for args in [&["examine"][..], &["examine", "field", "strategy"]] {
        let output = c.run(AUTHOR, args, "y\n");
        assert_eq!(output.code, 2);
        assert!(output.stderr.starts_with("使い方: sdh examine"));
    }
    assert_eq!(c.records(), []);
}

#[test]
fn ac_0012_22_method() {
    let c = Confirming::new(&full_project());
    let output = c.run(APPROVER, &["approve", "model"], "y\n");
    assert_eq!((output.code, output.stderr.trim_end()), (1, "前の工程 field の審査が有効ではありません。先に確認してください（sdh status）"));
    assert_eq!(c.records(), []);
}

/// field と strategy が有効で、model をまだ確認していない案件。
fn before_model(project: SpecProject) -> Confirming {
    let c = Confirming::new(&project);
    c.confirmed(&["field", "strategy"]);
    c
}

#[test]
fn ac_0012_23_author() {
    let c = before_model(full_project());
    c.0.git(&["-c", "user.email=Dev@example.com", "commit", "-q", "--amend", "--reset-author", "-m", "x"]);
    assert_eq!(c.0.git(&["log", "-1", "--format=%ae", "--", MODEL]), "Dev@example.com");
    let output = c.run("dev@example.com", &["approve", "model"], "y\n");
    assert_eq!(output.code, 1);
    assert!(output.stderr.contains("を最後に書いたのはあなた（dev@example.com）です。承認は書いた人以外しかできません"));
}

#[test]
fn ac_0012_24_author() {
    let c = before_model(full_project());
    c.0.write(MODEL, c.0.read(MODEL) + "# 変更\n");
    let output = c.run(APPROVER, &["approve", "model"], "y\n");
    let want = format!("{MODEL} にコミットしていない変更があります。書いた人以外が、コミットした内容を承認します");
    assert_eq!((output.code, output.stderr.trim_end()), (1, want.as_str()));
}

#[test]
fn ac_0012_25_author() {
    let c = before_model(full_project().with("README.md", "a\n"));
    c.0.write("README.md", "b\n");
    assert_eq!(c.run(APPROVER, &["approve", "model", "-y"], "").code, 0);
}

#[test]
fn ac_0012_26_author() {
    let c = Confirming::new(&full_project());
    let output = c.run("", &["examine", "field"], "y\n");
    assert_eq!((output.code, output.stderr.trim_end()), (2, "確認した人が分かりません。git config user.email を設定してください"));
}

#[test]
fn ac_0012_27_author() {
    let c = Confirming::new(&full_project());
    assert_eq!(c.0.git(&["log", "-1", "--format=%ae", "--", "spec/field.yaml"]), AUTHOR);
    assert_eq!(c.run(AUTHOR, &["examine", "field"], "y\n").code, 0);
    assert!(c.0.read("spec/examinations/field.yaml").contains(&format!("by: {AUTHOR}\n")));
}

#[test]
fn ac_0012_78_author() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field", "strategy", "model"]).settle(&["feature"]);
    let waiver = "format: sdh/acceptances@1\nacceptances:\n    - law: L\n      trace: spec/features/FEAT-0001.yaml:1\n      message: m\n      reason: r\n      bundle: feature\n      by: reviewer@example.com\n      at: \"2026-01-01T00:00:00Z\"\n";
    c.0.write("spec/acceptances.yaml", waiver);
    c.commit_as(APPROVER);
    assert_eq!(c.0.git(&["log", "-1", "--format=%ae", "--", "spec/acceptances.yaml"]), APPROVER);
    assert_eq!(c.run(APPROVER, &["approve", "feature", "-y"], "").code, 0);
    c.replace("spec/acceptances.yaml", "reason: r\n", "reason: 書き直した\n");
    assert!(!c.is_valid("feature"));
    assert_eq!(c.run(APPROVER, &["approve", "feature", "-y"], "").code, 0);
}

/// 流れが通るコンテキストが無い、というエラーが strategy のファイルにある案件。
fn with_strategy_error() -> Confirming {
    Confirming::new(&full_project().replacing("spec/flows/FLOW-0001.yaml", "context: main", "context: nowhere"))
}

#[test]
fn ac_0012_33_error() {
    let c = with_strategy_error();
    c.confirmed(&["field"]);
    let output = c.run(AUTHOR, &["examine", "strategy"], "y\n");
    assert_eq!(output.code, 1);
    assert_eq!(output.stdout.lines().next(), Some("strategy に関わるエラーが 1 件あります。直してから確認してください"));
    assert!(!c.exists("spec/examinations/strategy.yaml"));
}

#[test]
fn ac_0012_34_error() {
    let c = with_strategy_error();
    assert_eq!(c.run(AUTHOR, &["examine", "field", "-y"], "").code, 0);
}

#[test]
fn ac_0012_35_error() {
    // domain のコードが infrastructure のコードに依存している
    let c = Confirming::new(
        &full_project()
            .replacing(
                "spec/field.yaml",
                "context: main, layer: domain }\n",
                "context: main, layer: domain }\n    - { match: \"src/main/infrastructure/**\", context: main, layer: infrastructure }\n",
            )
            .with("go.mod", "module m\n\ngo 1.22\n")
            .with("src/main/infrastructure/db.go", "package infrastructure\n\ntype DB struct{}\n")
            .with("src/main/domain/loan.go", "package domain\n\nimport \"m/src/main/infrastructure\"\n\ntype Loan struct{ db infrastructure.DB }\n\ntype Money struct{}\n"),
    );
    c.confirmed(&["field", "strategy", "model", "feature"]).receipt(&[("0001-01", "pass")], false);
    let output = c.run(APPROVER, &["approve", "verify"], "y\n");
    assert_eq!(output.code, 1);
    let errors: Vec<&str> = output.stdout.lines().collect();
    assert_eq!(errors[0], "verify に関わるエラーが 1 件あります。直してから確認してください");
    assert!(errors[1].contains(" src/main/domain/loan.go"));
}

#[test]
fn ac_0012_36_error() {
    let c = Confirming::new(&super::confirm::with_field_warning());
    let output = c.run(AUTHOR, &["examine", "field", "-y"], &reasons());
    assert!(output.stdout.contains("[警告]") && output.code == 0);
}

/// AC-0024-36 の sdh examine の部分。判定の結果と同じエラーを示す。sdh check・sdh hook stop との比較は feat_0024_command.rs にある。
#[test]
fn ac_0024_36_examine_shows_the_judged_error() {
    let c = Confirming::new(&full_project());
    c.replace("spec/field.yaml", "contexts: [main]", "contexts: [main, none]");
    let report = c.with(|p| collector().report(p.loaded, None));
    let errors: Vec<_> = report.findings.iter().filter(|f| f.severity == Severity::Error).collect();
    println!("実際: 判定のエラー={errors:?}");
    assert_eq!(errors.len(), 1);
    assert!(errors[0].trace[0].starts_with("spec/field.yaml"));
    let output = c.run(AUTHOR, &["examine", "field"], "y\n");
    let want = format!("  [エラー] {} {} {}", errors[0].law, errors[0].trace[0], errors[0].message);
    assert_eq!((output.code, output.stdout.lines().collect::<Vec<_>>()[1..].to_vec()), (1, vec![want.as_str()]));
}

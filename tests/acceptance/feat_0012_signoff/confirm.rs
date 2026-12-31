//! 確認のときの質問・表示・理由の入力。

use sdh::confirmation::application::judging::Judging;
use sdh::confirmation::application::signing::Signing;
use sdh::confirmation::domain::resolution::{Resolution, ResolutionRecords};
use sdh::confirmation::domain::signoff::{RecordedFile, SignedBy, Signoff};
use sdh::confirmation::presentation::content::content_text;
use sdh::foundation::domain::digest::blob_id;
use sdh::specification::application::load::LoadedSpec;
use sdh::specification::domain::bundle::{BundleName, Stage};
use sdh::verdict::domain::confirmed::SignoffKind;
use sdh::verdict::domain::decision_point::DecisionPoint;
use sdh::verdict::domain::finding::{AppliedWaiver, Finding};
use sdh::verdict::domain::impact::Impact;
use sdh::verdict::domain::report::Report;

use super::solo::SOLO;
use crate::support::Workspace;
use crate::support::confirming::*;
use crate::support::spec_project::{HARNESS, SpecProject};

const FIELD: &str = "spec/field.yaml";
const FIELD_RECORD: &str = "spec/examinations/field.yaml";

/// field.yaml を指す警告（テストから受入基準の ID を読めない）が 1 件ある案件。
pub fn with_field_warning() -> SpecProject {
    full_project()
        .replacing(FEATURE, "title: t\n", "title: t\nstatus: live\n")
        .with("go.mod", "module m\n\ngo 1.22\n")
        .with("src/main/domain/loan.go", "package domain\n\ntype Loan struct{}\n\ntype Money struct{}\n")
        .with("src/main/domain/loan_test.go", "package domain\n\nimport \"testing\"\n\nfunc TestLoan(t *testing.T) {}\n")
}

#[test]
fn ac_0012_51_confirm() {
    for (answer, goes_on) in [("y\n", true), ("YES\n", true), ("n\n", false), ("\n", false), ("", false)] {
        let c = Confirming::new(&full_project());
        let output = c.run(AUTHOR, &["examine", "field"], answer);
        assert!(output.stdout.contains("\n審査 しますか？ [y/N] "));
        assert_eq!((output.code, c.exists(FIELD_RECORD)), if goes_on { (0, true) } else { (1, false) });
        assert_eq!(output.stdout.ends_with("やめました\n"), !goes_on);
    }
}

#[test]
fn ac_0012_52_confirm() {
    for args in [["examine", "field", "-y"], ["examine", "field", "--yes"], ["examine", "-y", "field"]] {
        let c = Confirming::new(&full_project());
        let output = c.run(AUTHOR, &args, "");
        assert!(output.stdout.contains("\n審査します（-y）\n") && !output.stdout.contains("[y/N]"));
        assert_eq!((output.code, c.exists(FIELD_RECORD)), (0, true));
    }
}

#[test]
fn ac_0012_53_confirm() {
    let w = Workspace::empty();
    w.init_git(AUTHOR).write(FIELD, "a\nb\nc\nd\ne\nf\ng\n").write("spec/same.yaml", "s\n").write("spec/new.yaml", "1\n2\n3\n");
    let old = w.git(&["hash-object", "-w", FIELD]);
    w.write(FIELD, "a\nb\nc\nX\ne\nf\ng\n");
    let file = |path: &str| RecordedFile { path: path.into(), blob: blob_id(w.read(path).as_bytes()) };
    let previous = [RecordedFile { path: FIELD.into(), blob: old }, file("spec/same.yaml")];
    let text = content_text(w.path(), &[file(FIELD), file("spec/same.yaml"), file("spec/new.yaml")], &previous, None);
    println!("実際: 内容={text}");
    let want = "  spec/field.yaml（+1 行 / -1 行）
    @@ 2 行目あたり @@
      b
      c
    + X
    - d
      e
      f
  spec/same.yaml（前回から変わっていない）
  spec/new.yaml（3 行。前回の確認に無いファイル）
";
    assert_eq!(text, want);
}

/// 記録の field.yaml のブロブを、git に無いものにする。
fn forget_blob(c: &Confirming, mut record: Signoff) {
    record.files.iter_mut().find(|f| f.path == FIELD).unwrap().blob = "1".repeat(40);
    c.save(&record);
}

#[test]
fn ac_0012_54_confirm() {
    let c = Confirming::new(&full_project());
    forget_blob(&c, c.signed(SignoffKind::Examination, "field", AUTHOR, "2026-01-01T00:00:00Z"));
    let output = c.run(AUTHOR, &["examine", "field"], "y\n");
    assert!(output.stdout.contains("  spec/field.yaml（変わった。前回の内容を git から取り出せないので、差分は示せない）\n"));
    assert_eq!(output.code, 0);
}

#[test]
fn ac_0012_55_confirm() {
    let shown = |findings: &str| {
        let c = Confirming::new(&full_project().with("spec/harness.yaml", SOLO));
        c.confirmed(&["field", "strategy"]);
        c.reviewed("model", findings);
        let output = c.run(AUTHOR, &["examine", "model"], "y\n");
        assert_eq!(output.code, 0);
        output.stdout
    };
    let head = "  AI レビュー：1 回目。spec-reviewer・domain-reviewer・flow-reviewer\n";
    let declined = "{ level: Low, basis: confirmed, summary: 名前が広い, at: spec/contexts/a/model.yaml, resolution: declined, reason: 業務の用語 }";
    let left = shown(&format!("{declined}, {{ level: Low, basis: confirmed, summary: 理由が無い, resolution: false_positive, reason: 書いてある }}"));
    let want = "  [直さないとした] spec-reviewer spec/contexts/a/model.yaml 名前が広い\n    理由: 業務の用語\n  [指摘の誤りとした] spec-reviewer 理由が無い\n    理由: 書いてある\n";
    assert!(left.contains(&format!("{head}{want}")));
    assert!(shown("").contains(&format!("{head}  直さずに残した指摘はありません\n")));
}

#[test]
fn ac_0012_56_reason() {
    let c = Confirming::new(&undecided_field());
    assert_eq!(c.points("field").len(), 2);
    let output = c.run(AUTHOR, &["examine", "field", "-y"], "一つ目\n二つ目\n");
    assert_eq!(output.code, 0);
    let record = c.files().signoff(SignoffKind::Examination, &bundle("field")).unwrap().unwrap();
    let entries = c.files().resolutions(&bundle("field")).unwrap().entries;
    println!("実際: 審査={record:?} 対処={entries:#?}");
    assert_eq!(entries.iter().map(|e| e.note.as_str()).collect::<Vec<_>>(), ["一つ目", "二つ目"]);
    for entry in &entries {
        assert_eq!((entry.how.as_str(), entry.via.as_str()), ("accepted", "examine"));
        assert_eq!((&entry.by, &entry.at), (&record.by, &record.at));
    }
}

#[test]
fn ac_0012_57_reason() {
    let c = Confirming::new(&undecided_field());
    let output = c.run(AUTHOR, &["examine", "field", "-y"], "\n理由\n");
    assert_eq!(output.stdout.matches("理由は省略できません。そのままでよいとした理由を書いてください").count(), 1);
    assert!(output.stdout.ends_with("理由が無いので、やめました（何も記録していません）\n"));
    assert_eq!(output.code, 1);
    assert_eq!(c.records(), []);
}

#[test]
fn ac_0012_58_reason() {
    let c = Confirming::new(&undecided_field());
    let points = c.points("field");
    let at = "2025-12-01T00:00:00Z";
    let mut records = ResolutionRecords::empty(&bundle("field"));
    let entries = vec![
        Resolution::accepted(&points[0].key, "題", "前に決めた理由", APPROVER, at, "examine"),
        Resolution::accepted(&points[1].key, "題", "古い理由", APPROVER, at, "examine"),
        Resolution::fixed(&points[1].key, "題", "直したはず", APPROVER, at),
    ];
    records.add(&bundle("field"), entries.clone());
    c.files().save_resolutions(&bundle("field"), &records).unwrap();
    let output = c.run(AUTHOR, &["examine", "field", "-y"], "新しい理由\n");
    assert_eq!(output.code, 0);
    assert!(output.stdout.contains("前にそのままでよいと決めたので、聞き直しません") && output.stdout.contains("前に決めた理由"));
    let saved = c.files().resolutions(&bundle("field")).unwrap().entries;
    println!("実際: 対処={saved:#?}");
    assert_eq!(saved[..3], entries);
    assert_eq!(saved[3..].iter().map(|e| (e.key.clone(), e.note.as_str())).collect::<Vec<_>>(), [(points[1].key.to_string(), "新しい理由")]);
}

/// path のブロブが blob で、日時が at の記録を保存する。
fn record_with(c: &Confirming, kind: SignoffKind, name: &str, at: &str, files: &[(&str, &str)]) {
    let files = files.iter().map(|(path, blob)| RecordedFile { path: path.to_string(), blob: blob.to_string() }).collect();
    let signed = SignedBy { by: AUTHOR.into(), at: at.into(), tool_version: VERSION.into() };
    c.save(&Signoff::new(kind, &bundle(name), &signed, files, None));
}

#[test]
fn ac_0012_72_confirm() {
    use SignoffKind::{Approval, Examination};
    let (early, late) = ("2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z");
    let c = Confirming::new(&full_project());
    let base = |fold: &[Stage]| {
        let fold = fold.iter().map(|stage| (*stage, Examination)).collect();
        let signing = Signing { bundle: bundle("model"), kind: Approval, is_solo: false, fold, who: APPROVER.into(), files: vec![] };
        let files: Vec<(String, String)> = c.with(|p| p.previous_files(&signing)).into_iter().map(|f| (f.path, f.blob)).collect();
        println!("実際: 差分のもと={files:?}");
        files
    };
    let want = |files: &[(&str, &str)]| files.iter().map(|(p, b)| (p.to_string(), b.to_string())).collect::<Vec<_>>();
    // (3) model の記録が無い
    record_with(&c, Examination, "field", early, &[(FIELD, "field")]);
    record_with(&c, Examination, "strategy", early, &[("spec/map.yaml", "strategy")]);
    assert_eq!(base(&[]), want(&[(FIELD, "field"), ("spec/map.yaml", "strategy")]));
    // (2) model の審査の記録だけがある
    record_with(&c, Examination, "model", late, &[(FIELD, "examined")]);
    assert_eq!(base(&[]), want(&[(FIELD, "examined")]));
    // (1) 審査のほうが新しくても、承認の記録を使う
    record_with(&c, Approval, "model", early, &[(FIELD, "approved")]);
    assert_eq!(base(&[]), want(&[(FIELD, "approved")]));
    // (4) まとめるときは、それぞれのいちばん新しい記録を合わせる
    record_with(&c, Examination, "model", late, &[(FIELD, "examined"), (MODEL, "examined")]);
    let mut merged = base(&[Stage::Field]);
    merged.sort();
    assert_eq!(merged, want(&[(MODEL, "examined"), (FIELD, "field")]));
}

/// 決めた結果を返す判定。
struct FixedJudging {
    report: Report,
    points: Vec<DecisionPoint>,
}

impl Judging for FixedJudging {
    fn report(&self, _: &LoadedSpec, _: Option<&str>) -> Report {
        self.report.clone()
    }

    fn decision_points(&self, _: &LoadedSpec, _: &BundleName) -> Result<Vec<DecisionPoint>, String> {
        Ok(self.points.clone())
    }

    fn impact(&self, _: &LoadedSpec, _: &Report, change: &str) -> Result<Impact, String> {
        Err(change.to_string())
    }
}

#[test]
fn ac_0012_73_confirm() {
    let c = Confirming::new(&undecided_field());
    let warning = |message: &str| Finding::warning("LAW-X", message.into(), format!("{message}の問い")).at(["spec/field.yaml:1"]);
    let accepted = Finding { waiver: Some(AppliedWaiver { until: String::new(), expired: false }), ..warning("受容した警告") };
    let mut report = c.with(|p| collector().report(p.loaded, None));
    report.findings = vec![warning("残る警告"), accepted];
    report.unobserved.truncate(1);
    report.assumptions = vec!["仮定した値".into()];
    let unobserved = format!("  - {}：{}\n", report.unobserved[0].what, report.unobserved[0].reason);
    let points = c.points("field")[..1].to_vec();
    let title = points[0].title.clone();
    let output = c.call_judged(&["examine", "field"], "n\n", &|| Ok(()), &FixedJudging { report, points });
    let mut rest = output.stdout.as_str();
    for want in [
        "\n■ 要チェック項目",
        &title,
        "\n■ 決めること\n",
        "  [警告] LAW-X spec/field.yaml:1 残る警告\n    問い: 残る警告の問い\n",
        "  [受容済み] LAW-X spec/field.yaml:1 受容した警告\n",
        "\n■ 仮定",
        "  - 仮定した値\n",
        "\n■ 未観測",
        &unobserved,
        "[y/N]",
    ] {
        rest = rest.split_once(want).unwrap_or_else(|| panic!("「{want}」が、この順に無い")).1;
    }
    assert_eq!(output.stdout.matches("問い: ").count(), 1);
}

#[test]
fn ac_0012_74_confirm() {
    let c = Confirming::new(&with_field_warning());
    let accepted = c.run(AUTHOR, &["accept", "--law", "AC-TEST", "--at", FIELD, "--reason", "r", "--until", "2999-12-31"], "y\n");
    assert_eq!(accepted.code, 0);
    let shown = |today: &str| c.run(AUTHOR, &["examine", "--today", today, "field"], "n\n").stdout;
    let within = shown("2999-12-31");
    assert!(within.contains("  [受容済み（見直しの期限 2999-12-31）] AC-TEST spec/field.yaml ") && !within.contains("問い: "));
    let expired = shown("3000-01-01");
    let (_, after) = expired.split_once("  [警告・受容の期限切れ（見直しの期限 2999-12-31）] AC-TEST spec/field.yaml ").expect("期限切れの行が無い");
    assert!(after.lines().nth(1).unwrap().starts_with("    問い: "));
    c.0.write("votes.yaml", votes(3));
    let from = c.0.join("votes.yaml");
    for args in [&["examine"][..], &["approve"], &["panel", "--from", from.to_str().unwrap()]] {
        let output = c.run(AUTHOR, &[args, &["--today", "3000-1-1", "field"]].concat(), "y\n");
        assert_eq!((output.code, output.stderr.trim_end()), (2, "--today は YYYY-MM-DD の日付です: 3000-1-1"));
    }
}

#[test]
fn ac_0012_75_reason() {
    let project = full_project()
        .with("spec/harness.yaml", &format!("{HARNESS}review:\n  rework:\n    rounds: 1\n"))
        .replacing(FIELD, "external_contracts: []\n", "")
        .with(MODEL, UNDECIDED_MODEL);
    let prepared = || {
        let c = Confirming::new(&project);
        c.settle(&["strategy"]);
        forget_blob(&c, c.signed(SignoffKind::Examination, "field", AUTHOR, "2026-01-01T00:00:00Z"));
        assert_eq!((c.points("field").len(), c.points("model").len()), (1, 1));
        c
    };
    let c = prepared();
    assert_eq!(c.run(APPROVER, &["approve", "model", "-y"], "検査範囲の理由\nモデルの理由\n").code, 0);
    for (name, reason) in [("field", "検査範囲の理由"), ("model", "モデルの理由")] {
        let entries = c.files().resolutions(&bundle(name)).unwrap().entries;
        println!("実際: {name} の対処={entries:?}");
        assert_eq!(entries.iter().map(|e| e.note.as_str()).collect::<Vec<_>>(), [reason]);
    }
    let c = prepared();
    let before = c.records();
    assert_eq!(c.run(APPROVER, &["approve", "model", "-y"], "検査範囲の理由\n").code, 1);
    assert_eq!(c.records(), before);
}

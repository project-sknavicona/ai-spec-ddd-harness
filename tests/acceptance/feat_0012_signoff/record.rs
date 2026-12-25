//! 審査・承認の記録の形と、有効・失効・まだの状態。

use sdh::confirmation::domain::signoff::RecordedFile;
use sdh::foundation::domain::digest::blob_id;
use sdh::foundation::infrastructure::git;
use sdh::verdict::domain::confirmed::{SignoffKind, SignoffStatus};

use crate::support::confirming::*;
use crate::support::spec_project::HARNESS;

const FIELD: &str = "spec/field.yaml";
const FIELD_RECORD: &str = "spec/examinations/field.yaml";
const CHANGE_RECORD: &str = "spec/approvals/change-CHG-0001.yaml";

/// 変更要求が 1 つある案件。
fn with_change() -> Confirming {
    Confirming::new(&full_project().with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Loan", "")))
}

#[test]
fn ac_0012_05_record() {
    let c = with_change();
    c.receipt(&[("0001-01", "pass")], false);
    assert_eq!(c.run(APPROVER, &["approve", "-y", "change:CHG-0001"], &reasons()).code, 0);
    assert_eq!(c.run(AUTHOR, &["examine", "-y", "field"], "").code, 0);
    for (path, kind, bundle, by) in [(CHANGE_RECORD, "approval", "change:CHG-0001", APPROVER), (FIELD_RECORD, "examination", "field", AUTHOR)] {
        let record = c.0.read(path);
        println!("実際: {path}={record}");
        assert_eq!(top_keys(&record)[..7], ["format", "kind", "bundle", "by", "at", "tool_version", "files"]);
        assert!(record.starts_with(&format!("format: sdh/signoff@1\nkind: {kind}\nbundle: {bundle}\nby: {by}\n")));
        assert!(regex::Regex::new(r#"(?m)^at: "\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(Z|[+-]\d\d:\d\d)"$"#).unwrap().is_match(&record));
        assert!(record.contains("tool_version: 0.9.19\nfiles:\n    - path: spec/"));
    }
    let blob = blob_id(c.0.read(FIELD).as_bytes());
    assert!(c.0.read(FIELD_RECORD).contains(&format!("files:\n    - path: spec/field.yaml\n      blob: {blob}\n")));
}

#[test]
fn ac_0012_06_record() {
    let c = with_change();
    c.0.write("spec/harness.yaml", format!("{HARNESS}review:\n  rework:\n    rounds: 1\n"));
    c.commit_as(AUTHOR);
    c.run(AUTHOR, &["examine", "-y", "field"], "");
    c.receipt(&[("0001-01", "pass")], false);
    c.run(APPROVER, &["approve", "-y", "change:CHG-0001"], &reasons());
    let keys = |path: &str| {
        let record = c.0.read(path);
        println!("実際: {path}={record}");
        ["round", "epoch", "via"].map(|key| top_keys(&record).contains(&key))
    };
    assert_eq!(keys(FIELD_RECORD), [true, true, false]);
    assert!(c.0.read(FIELD_RECORD).contains("round: 1\n"));
    assert_eq!(keys(CHANGE_RECORD), [false, false, false]);
    // field の内容を変えると、model の承認に field と strategy がまとまる
    c.commit(FIELD, &(c.0.read(FIELD) + "# 変更\n"));
    assert_eq!(c.run(APPROVER, &["approve", "-y", "model"], &reasons()).code, 0);
    assert_eq!(keys(FIELD_RECORD), [true, true, true]);
    assert_eq!(keys("spec/approvals/model.yaml"), [true, true, false]);
}

#[test]
fn ac_0012_07_record() {
    let c = Confirming::new(&full_project());
    let written = "format: sdh/signoff@1\nkind: approval\nbundle: model\nby: a@example.com\nat: \"2026-01-01T00:00:00Z\"\ntool_version: 0.5.0\nfiles:\n    - path: spec/field.yaml\n      blob: d2aa430da44aa03160c21c5dee4ece0b64a3b84e\n";
    c.0.write("spec/approvals/model.yaml", written);
    let record = c.files().signoff(SignoffKind::Approval, &bundle("model")).unwrap().unwrap();
    c.0.remove("spec/approvals/model.yaml");
    c.save(&record);
    let saved = c.0.read("spec/approvals/model.yaml");
    println!("実際: 保存した記録={saved}");
    assert_eq!(saved, written);
}

#[test]
fn ac_0012_08_record() {
    let (crlf, with_nul) = (b"a\r\n".as_slice(), b"a\r\n\0b\r\n".as_slice());
    for setting in ["true", "input", "unset"] {
        // 改行の設定は案件ごとに 1 回だけ読むので、設定ごとに案件を分ける
        let c = Confirming::new(&full_project());
        // nul.txt は、Windows では使えない名前
        c.0.write("crlf.txt", crlf).write("with-nul.txt", with_nul);
        if setting == "unset" { c.0.git(&["config", "--unset", "core.autocrlf"]) } else { c.0.git(&["config", "core.autocrlf", setting]) };
        // 端末の設定で変換する環境では、リポジトリの設定を消しても「未設定」にならない
        let converts = git::run(c.0.path(), &["config", "core.autocrlf"]).is_ok_and(|v| v.trim() != "false");
        assert!(converts || setting == "unset");
        for (file, content, lf) in [("crlf.txt", crlf, b"a\n".as_slice()), ("with-nul.txt", with_nul, with_nul)] {
            let id = git::file_blob_id(c.0.path(), content);
            println!("実際: autocrlf={setting} {file}={id}");
            assert_eq!(id, c.0.git(&["hash-object", file]));
            assert_eq!(id, blob_id(if converts { lf } else { content }));
        }
    }
    let c = Confirming::new(&full_project());
    // 記録に書く値も、同じ規則で求める
    c.0.write(FIELD, c.0.read(FIELD).replace('\n', "\r\n")).git(&["config", "core.autocrlf", "true"]);
    let files = c.with(|p| p.snapshot(&bundle("field")).unwrap());
    assert_eq!(files, [RecordedFile { path: FIELD.into(), blob: c.0.git(&["hash-object", FIELD]) }]);
}

#[test]
fn ac_0012_09_record() {
    let c = Confirming::new(&full_project());
    let waiver = |law: &str, bundle: &str| {
        format!("    - law: {law}\n      trace: spec/a.yaml:1\n      message: m\n      reason: r\n      bundle: {bundle}\n      by: a@example.com\n      at: \"2026-01-01T00:00:00Z\"\n")
    };
    let (field, feature) = (waiver("LAW-A", "field"), waiver("LAW-B", "feature:FEAT-0012"));
    c.0.write("spec/acceptances.yaml", format!("format: sdh/acceptances@1\nacceptances:\n{field}{feature}"));
    let snapshot = |name: &str| {
        let files = c.with(|p| p.snapshot(&bundle(name)).unwrap());
        println!("実際: {name}={files:?}");
        files.into_iter().filter(|f| f.path.contains("acceptances")).collect::<Vec<_>>()
    };
    // その工程成果物の受容だけの一覧を、字下げなしで書いたもののブロブ ID
    let digest = |own: &str| blob_id(own.lines().map(|line| format!("{}\n", &line[4..])).collect::<String>().as_bytes());
    let entry = |name: &str, own: &str| vec![RecordedFile { path: format!("spec/acceptances.yaml#{name}"), blob: digest(own) }];
    assert_eq!(snapshot("field"), entry("field", &field));
    assert_eq!(snapshot("feature"), entry("feature", &feature));
    assert_eq!(snapshot("strategy"), []);
}

#[test]
fn ac_0012_10_stale() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field"]);
    let original = c.0.read(FIELD);
    c.0.write(FIELD, original.clone() + "# 変更\n");
    let state = c.state("field");
    assert_eq!((state.status, state.reason.as_str()), (SignoffStatus::Stale, "記録の後に変わったファイルがある：spec/field.yaml"));
    c.0.write(FIELD, original);
    assert!(c.is_valid("field"));
}

#[test]
fn ac_0012_11_stale() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field", "strategy"]);
    let flow = c.0.read("spec/flows/FLOW-0001.yaml");
    c.0.write("spec/flows/FLOW-0002.yaml", flow.replace("FLOW-0001", "FLOW-0002"));
    let state = c.state("strategy");
    assert_eq!(state.status, SignoffStatus::Stale);
    assert!(state.reason.contains("spec/flows/FLOW-0002.yaml") && !state.reason.contains("FLOW-0001"));
    c.0.remove("spec/flows/FLOW-0002.yaml");
    assert!(c.is_valid("strategy"));
    c.0.remove("spec/flows/FLOW-0001.yaml");
    let state = c.state("strategy");
    assert_eq!(state.status, SignoffStatus::Stale);
    assert!(state.reason.contains("spec/flows/FLOW-0001.yaml"));
}

#[test]
fn ac_0012_12_stale() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field", "strategy"]);
    assert!(c.is_valid("strategy"));
    c.0.write(FIELD, c.0.read(FIELD) + "# 変更\n");
    let state = c.state("strategy");
    assert_eq!((state.status, state.reason.as_str()), (SignoffStatus::Stale, "前の工程（field）の審査が有効でない"));
}

#[test]
fn ac_0012_13_stale() {
    let c = Confirming::new(&full_project());
    let record = c.signed(SignoffKind::Examination, "field", AUTHOR, "2026-01-01T00:00:00Z");
    let status = |recorded: &str, min: &str| {
        c.save(&sdh::confirmation::domain::signoff::Signoff { tool_version: recorded.into(), ..record.clone() });
        c.0.write("spec/harness.yaml", format!("{HARNESS}min_tool_version: {min}\n"));
        println!("実際: 記録={recorded} 下限={min}");
        let state = c.state("field");
        (state.status, state.reason)
    };
    let valid = (SignoffStatus::Valid, String::new());
    assert_eq!(status("0.9.0", "0.9.0"), valid);
    let reason = "min_tool_version 0.10.0 より古い sdh コマンド（0.9.0）での記録";
    assert_eq!(status("0.9.0", "0.10.0"), (SignoffStatus::Stale, reason.into()));
    assert_eq!(status("v0.9.0", "0.9.0"), valid);
    assert_eq!(status("1.0", "1.0.0"), valid);
    assert_eq!(status("1.0.0", "\"1.0\""), valid);
}

#[test]
fn ac_0012_14_stale() {
    let c = Confirming::new(&full_project());
    assert_eq!(c.state("field").status, SignoffStatus::Missing);
    c.0.write(FIELD_RECORD, "a: [b\n");
    assert_eq!(c.state("field").status, SignoffStatus::Stale);
}

#[test]
fn ac_0012_80_record() {
    let c = Confirming::new(
        &full_project()
            .with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Loan", ""))
            .with(MODEL, UNDECIDED_MODEL),
    );
    c.confirmed(&["field", "strategy", "model"]).settle(&["change:CHG-0001"]);
    c.commit(MODEL, &(c.0.read(MODEL) + "# 変更\n"));
    assert_eq!(c.points("model").len(), 1);
    let approved = c.run(APPROVER, &["approve", "-y", "model"], "理由\n");
    let want = "記録しました：spec/approvals/model.yaml・spec/resolutions/model.yaml（この記録をコミットしてください。model は見直しの後 2 回目）";
    assert_eq!(last_line(&approved.stdout).trim_start_matches("    理由："), want);
    c.receipt(&[("0001-01", "pass")], false);
    let approved = c.run(APPROVER, &["approve", "-y", "change:CHG-0001"], "");
    assert_eq!(last_line(&approved.stdout), "記録しました：spec/approvals/change-CHG-0001.yaml（この記録をコミットしてください）");
}

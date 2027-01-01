//! 一人で通す条件と、一人で通した工程の状態。

use sdh::confirmation::domain::signoff::Signoff;
use sdh::confirmation::domain::solo::Method;
use sdh::verdict::domain::confirmed::{SignoffKind, SignoffStatus};

use crate::support::confirming::*;
use crate::support::spec_project::{HARNESS, SpecProject};

/// どの承認の工程も、dev@example.com が一人で通せる harness.yaml。
pub const SOLO: &str = "format: sdh/harness@1\nreview:\n  solo:\n    stages: [model, feature, verify, change]\n    trusted: [dev@example.com]\n";
const HARNESS_FILE: &str = "spec/harness.yaml";
const EXAMINED: &str = "spec/examinations/model.yaml";

/// SOLO に、条件を足したもの。
fn solo_with(condition: &str) -> String {
    format!("{SOLO}    {condition}\n")
}

/// field と strategy が有効で、model を一人で通せる案件。
fn solo_project() -> Confirming {
    let c = Confirming::new(&full_project().with(HARNESS_FILE, SOLO));
    c.confirmed(&["field", "strategy"]);
    c
}

/// 承認が要る理由。一人で通せるなら空。
fn needed(c: &Confirming, name: &str) -> Vec<String> {
    let method = c.with(|p| p.method(&bundle(name)));
    println!("実際: {name} の確認の方法={method:?}");
    match method {
        Method::Solo => vec![],
        Method::ApprovalNeeded(reasons) => reasons,
        other => panic!("{other:?}"),
    }
}

/// コンテキスト a と b のモデルがある案件。
fn two_contexts(harness: &str) -> SpecProject {
    let model = |context: &str| format!("format: sdh/model@1\ncontext: {context}\n");
    SpecProject::new()
        .with(HARNESS_FILE, harness)
        .with("spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\nlaws: [builtin/*]\n")
        .with("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - name: a\n  - name: b\n")
        .with("spec/contexts/a/model.yaml", &model("a"))
        .with("spec/contexts/b/model.yaml", &model("b"))
}

#[test]
fn ac_0012_37_solo() {
    let harness = SOLO.replace("[model, feature, verify, change]", "[feature]") + "    always_approve: [spec/contexts/**]\n    max_contexts: 1\n";
    let c = Confirming::new(&two_contexts(&harness));
    let output = c.run(AUTHOR, &["examine", "model"], "y\n");
    assert_eq!(output.code, 1);
    for want in [
        "工程 model が、一人で通してよい工程（review.solo.stages）に入っていない",
        "必ず承認が要るファイル（review.solo.always_approve）を含む",
        "2 個のコンテキストにまたがる（上限 1）：a・b",
    ] {
        assert!(output.stderr.contains(want), "{want}");
    }
}

#[test]
fn ac_0012_38_solo() {
    let rollback = "rollback: 戻す\n";
    let project = full_project()
        .with(HARNESS_FILE, &solo_with("max_corrections: 0"))
        .with("spec/changes/CHG-0002.yaml", &change("CHG-0002", "Loan", rollback))
        .with("spec/changes/CHG-0003.yaml", &change("CHG-0003", "FLOW-0001", rollback));
    let c = Confirming::new(&project);
    assert_eq!(needed(&c, "feature"), ["不備の訂正（cause: correction）の変更要求が 1 件ある（上限 0）：CHG-0002"]);
    assert_eq!(needed(&c, "change:CHG-0002"), [""; 0]);
    c.0.write(HARNESS_FILE, SOLO);
    assert_eq!(needed(&c, "feature"), [""; 0]);
}

#[test]
fn ac_0012_39_solo() {
    let file = "spec/changes/CHG-0001.yaml";
    let c = Confirming::new(&full_project().with(HARNESS_FILE, SOLO).with(file, &change("CHG-0001", "Loan", "")));
    assert_eq!(needed(&c, "change:CHG-0001"), ["変更要求に、ロールバックの手順（rollback）が書かれていない"]);
    c.0.write(file, change("CHG-0001", "Loan", "rollback: 戻す\n"));
    assert_eq!(needed(&c, "change:CHG-0001"), [""; 0]);
}

#[test]
fn ac_0012_40_solo() {
    let c = Confirming::new(&full_project().with(HARNESS_FILE, &solo_with("max_rounds: 1")));
    c.reviewed("model", "");
    let review = c.0.read("spec/reviews/model.yaml");
    let round = |n: i64| c.0.write("spec/reviews/model.yaml", review.replace("round: 1\n", &format!("round: {n}\n")));
    round(2);
    assert_eq!(needed(&c, "model"), ["AI レビューが 2 回目で、まだ収束していない（上限 1 回）"]);
    c.0.write(HARNESS_FILE, SOLO);
    round(4);
    assert_eq!(needed(&c, "model"), [""; 0]);
    round(5);
    assert_eq!(needed(&c, "model"), ["AI レビューが 5 回目で、まだ収束していない（上限 4 回）"]);
}

#[test]
fn ac_0012_41_solo() {
    let c = Confirming::new(&full_project().with(HARNESS_FILE, &SOLO.replace("[dev@example.com]", "[\" Dev@Example.com \"]")));
    c.confirmed(&["field", "strategy"]);
    c.reviewed("model", "");
    let other = c.run("other@example.com", &["examine", "model", "-y"], "");
    assert_eq!(other.code, 1);
    assert!(other.stderr.contains("信頼する作者の一覧（spec/harness.yaml の review.solo.trusted）に入っていません"));
    assert_eq!(c.run("dev@example.com", &["examine", "model", "-y"], "").code, 0);
}

#[test]
fn ac_0012_42_solostate() {
    let c = solo_project();
    c.signed(SignoffKind::Examination, "model", AUTHOR, "2026-01-02T00:00:00Z");
    assert!(c.is_valid("model"));
    c.0.write(HARNESS_FILE, HARNESS);
    let state = c.state("model");
    assert_eq!((state.kind, state.status), (SignoffKind::Approval, SignoffStatus::Missing));
    c.0.write(HARNESS_FILE, SOLO).write("spec/contexts/b/model.yaml", "format: sdh/model@1\ncontext: b\n");
    let state = c.state("model");
    let want = "審査の記録はあるが、承認が要る：2 個のコンテキストにまたがる（上限 1）：b・main";
    assert_eq!((state.status, state.reason.as_str()), (SignoffStatus::Stale, want));
}

#[test]
fn ac_0012_43_solostate() {
    let c = solo_project();
    c.signed(SignoffKind::Examination, "model", AUTHOR, "2026-01-02T00:00:00Z");
    c.signed(SignoffKind::Approval, "model", APPROVER, "2026-01-02T00:00:00Z");
    c.0.write(HARNESS_FILE, solo_with("max_contexts: 0"));
    assert_eq!(needed(&c, "model").len(), 1);
    let state = c.state("model");
    assert_eq!((state.kind, state.status), (SignoffKind::Approval, SignoffStatus::Valid));
}

#[test]
fn ac_0012_67_solo() {
    let refused = |c: &Confirming, want: &str| {
        let output = c.run(AUTHOR, &["examine", "model", "-y"], "");
        let (first, rest) = output.stdout.split_once('\n').unwrap();
        assert_eq!((output.code, first), (1, "model を一人で通すには、AI レビューの記録が要ります"));
        assert!(rest.contains(want));
        assert!(!c.exists(EXAMINED));
    };
    refused(&solo_project(), "AI レビューの記録がありません");
    let c = solo_project();
    c.reviewed("model", "");
    c.commit(MODEL, &(c.0.read(MODEL) + "# 変更\n"));
    refused(&c, "AI レビューの後に、内容が変わっています");
    let c = solo_project();
    c.reviewed("model", "{ level: Low, basis: confirmed, summary: 曖昧, resolution: open }");
    refused(&c, "対処していない AI レビューの指摘が 1 件あります");
}

#[test]
fn ac_0012_68_solo() {
    let c = Confirming::new(&two_contexts(SOLO));
    assert_eq!(needed(&c, "model"), ["2 個のコンテキストにまたがる（上限 1）：a・b"]);
    c.0.write(HARNESS_FILE, solo_with("max_contexts: 2"));
    assert_eq!(needed(&c, "model"), [""; 0]);
}

/// 今の内容と違う内容を確認した、失効した承認の記録を用意する。
fn stale_approval(c: &Confirming) {
    let mut record: Signoff = c.signed(SignoffKind::Approval, "model", APPROVER, "2026-01-02T00:00:00Z");
    record.files.iter_mut().find(|f| f.path == MODEL).unwrap().blob = "1".repeat(40);
    c.save(&record);
}

const APPROVAL_IS_STALE: &str = "記録の後に変わったファイルがある：spec/contexts/main/model.yaml";

#[test]
fn ac_0012_69_solostate() {
    let c = solo_project();
    stale_approval(&c);
    c.signed(SignoffKind::Examination, "model", AUTHOR, "2026-01-03T00:00:00Z");
    let state = || {
        let state = c.state("model");
        (state.kind, state.status)
    };
    assert_eq!(state(), (SignoffKind::Examination, SignoffStatus::Valid));
    c.0.write(HARNESS_FILE, HARNESS);
    assert_eq!(state(), (SignoffKind::Approval, SignoffStatus::Stale));
    c.0.write(HARNESS_FILE, SOLO);
    assert_eq!(state(), (SignoffKind::Examination, SignoffStatus::Valid));
    c.0.write(MODEL, c.0.read(MODEL) + "# 変更\n");
    assert_eq!(state(), (SignoffKind::Examination, SignoffStatus::Stale));
}

#[test]
fn ac_0012_70_solostate() {
    let c = solo_project();
    stale_approval(&c);
    assert_eq!(needed(&c, "model"), [""; 0]);
    let state = c.state("model");
    assert_eq!((state.kind, state.status, state.reason.as_str()), (SignoffKind::Examination, SignoffStatus::Stale, APPROVAL_IS_STALE));
}

#[test]
fn ac_0012_71_solostate() {
    let c = solo_project();
    c.0.write(HARNESS_FILE, solo_with("max_contexts: 0"));
    stale_approval(&c);
    c.signed(SignoffKind::Examination, "model", AUTHOR, "2026-01-03T00:00:00Z");
    let state = c.state("model");
    assert_eq!((state.kind, state.status, state.reason.as_str()), (SignoffKind::Approval, SignoffStatus::Stale, APPROVAL_IS_STALE));
}

//! FEAT-0014-REWORK の受入テスト：確認の回数・前の工程をまとめる確認・見直しの提案・見直し・工程の状態（sdh status）。

mod status;

use sdh::confirmation::domain::change_amount::{ChangeAmount, Share};
use sdh::confirmation::domain::restart_proposal::{Confirming as ConfirmingStage, Limits};
use sdh::confirmation::domain::signoff::Signoff;
use sdh::specification::domain::bundle::Stage;
use sdh::verdict::domain::confirmed::SignoffKind::{self, Approval, Examination};

use super::feat_0012_signoff::solo::SOLO;
use super::support::confirming::*;
use super::support::spec_project::{HARNESS, SpecProject};

const FIELD: &str = "spec/field.yaml";
const FIELD_RECORD: &str = "spec/examinations/field.yaml";
const STRATEGY_RECORD: &str = "spec/examinations/strategy.yaml";
const MODEL_RECORD: &str = "spec/approvals/model.yaml";
const MAP: &str = "spec/strategic/context-map.yaml";
const RESTARTS: &str = "spec/restarts.yaml";
const AT: &str = "2026-01-01T00:00:00Z";

/// 見直しの目安を書いた harness.yaml。limits は `rounds: 1, diff_percent: 0` の形。
fn rework(limits: &str) -> String {
    format!("{HARNESS}review:\n  rework: {{ {limits} }}\n")
}

const ALL_ZERO: &str = "rounds: 0, max_stages: 0, diff_percent: 0, root_percent: 0, feature_percent: 0";

/// ファイルの末尾にコメントを足して、コミットする。
fn touch(c: &Confirming, path: &str) {
    c.commit(path, &(c.0.read(path) + "# 変更\n"));
}

/// 今の内容を count 回確認した記録を用意する。
fn sign_times(c: &Confirming, name: &str, count: usize) {
    for _ in 0..count {
        c.signed(own_kind(name), name, APPROVER, AT);
    }
}

fn record(c: &Confirming, kind: SignoffKind, name: &str) -> Signoff {
    let record = c.files().signoff(kind, &bundle(name)).unwrap().unwrap_or_else(|| panic!("{name} の記録が無い"));
    println!("実際: {name} の記録={record:?}");
    record
}

/// 目安を調べた結果の行。
fn limits(c: &Confirming, name: &str, fold: &[Stage]) -> Vec<String> {
    let lines = c.with(|p| p.check_limits(&bundle(name), fold)).iter().map(|limit| limit.line()).collect();
    println!("実際: {name} の目安={lines:#?}");
    lines
}

/// 行のうち、part を含む 1 つ。
fn line<'a>(lines: &'a [String], part: &str) -> &'a str {
    let found: Vec<&String> = lines.iter().filter(|line| line.contains(part)).collect();
    assert_eq!(found.len(), 1, "「{part}」の行");
    found[0]
}

fn is_over(line: &str) -> bool {
    assert!(line.starts_with("[目安を超えた] ") || line.starts_with("[目安の内] "));
    line.starts_with("[目安を超えた] ")
}

const DIFF: &str = "前回の確認からの差分";
const ELEMENTS: &str = "主要な要素（コンテキスト・集約・流れ）の追加・削除";
const FEATURES: &str = "変わったファイルに触れる機能仕様";

#[test]
fn ac_0014_01_count() {
    let c = Confirming::new(&full_project());
    let examine = || {
        assert_eq!(c.run(AUTHOR, &["examine", "field", "-y"], "").code, 0);
        record(&c, Examination, "field").round
    };
    assert_eq!(c.rounds(Stage::Field), 0);
    assert_eq!(examine(), 1);
    assert_eq!(c.rounds(Stage::Field), 1);
    touch(&c, FIELD);
    assert_eq!(examine(), 2);
    assert_eq!(c.rounds(Stage::Field), 2);
}

#[test]
fn ac_0014_02_count() {
    // 前の工程をまとめて確認すると、verify と同じ日時で記録される
    for at in [AT, "2026-01-02T00:00:00Z"] {
        let c = Confirming::new(&full_project());
        sign_times(&c, "field", 2);
        sign_times(&c, "strategy", 2);
        assert_eq!(c.all_rounds(), [2, 2, 0, 0, 0]);
        c.signed(Approval, "verify", APPROVER, at);
        assert_eq!(c.all_rounds()[..2], [0, 0], "{at}");
    }
}

#[test]
fn ac_0014_03_count() {
    let c = Confirming::new(&full_project());
    let restart = |from: &str| format!("    - from: {from}\n      reason: r\n      by: a@example.com\n      at: \"{AT}\"\n");
    c.0.write(RESTARTS, format!("format: sdh/restarts@1\nrestarts:\n{}{}", restart("strategy"), restart("feature")));
    let epoch = |stage| c.with(|p| p.next_round(stage)).map(|round| round.epoch);
    let epochs = [Stage::Field, Stage::Strategy, Stage::Model, Stage::Feature, Stage::Verify].map(epoch);
    println!("実際: epoch={epochs:?} change={:?}", epoch(Stage::Change));
    assert_eq!(epochs, [0, 1, 1, 2, 2].map(Some));
    // change の確認では回数を数えないので、記録にも書かない
    assert_eq!((epoch(Stage::Change), c.rounds(Stage::Change)), (None, 0));
}

#[test]
fn ac_0014_04_count() {
    let c = Confirming::new(&full_project());
    let base = c.signed(Approval, "model", APPROVER, AT);
    let used = |approval: (i64, &str, i64), examination: (i64, &str, i64), restarts: usize| {
        for (kind, (epoch, at, round)) in [("approval", approval), ("examination", examination)] {
            c.save(&Signoff { kind: kind.into(), epoch, at: at.into(), round, ..base.clone() });
        }
        let restart = "    - { from: model, reason: r, by: a, at: x }\n".repeat(restarts);
        c.0.write(RESTARTS, format!("format: sdh/restarts@1\nrestarts:\n{restart}    - {{ from: verify, reason: r, by: a, at: x }}\n"));
        c.rounds(Stage::Model)
    };
    let late = "2026-01-02T00:00:00Z";
    // 見直しの回数（epoch）の大きいほう。日時と round が大きいほうではない
    assert_eq!(used((1, AT, 2), (0, late, 5), 1), 2);
    // 同じなら、日時の新しいほう。時差は直して比べる
    assert_eq!(used((0, late, 2), (0, AT, 5), 0), 2);
    assert_eq!(used((0, "2026-01-02T00:00:00Z", 2), (0, "2026-01-02T08:00:00+09:00", 5), 0), 2);
    // さらに同じなら、round の大きいほう
    assert_eq!(used((0, AT, 3), (0, AT, 4), 0), 4);
    assert_eq!(used((0, AT, 4), (0, AT, 3), 0), 4);
}

#[test]
fn ac_0014_05_count() {
    let c = Confirming::new(&full_project());
    c.signed(Examination, "field", AUTHOR, AT);
    c.replace(FIELD_RECORD, "round: 1\nepoch: 0\n", "");
    assert_eq!(c.rounds(Stage::Field), 1);
}

#[test]
fn ac_0014_06_fold() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &rework("rounds: 2")));
    sign_times(&c, "field", 1);
    touch(&c, FIELD);
    let output = c.run(AUTHOR, &["examine", "strategy", "-y"], &reasons());
    assert!(output.code == 1 && output.stderr.contains("前の工程 field の審査が有効ではありません"));
}

#[test]
fn ac_0014_07_fold() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &rework("rounds: 2")));
    sign_times(&c, "field", 2);
    sign_times(&c, "strategy", 1);
    touch(&c, FIELD);
    assert_eq!(c.run(APPROVER, &["approve", "model", "-y"], &reasons()).code, 0);
    for (name, round) in [("field", 2), ("strategy", 1)] {
        let saved = record(&c, Examination, name);
        assert_eq!((saved.round, saved.via.as_str()), (round, "model"));
    }
    assert_eq!(record(&c, Approval, "model").via, "");
    assert!(c.is_valid("model"));
}

#[test]
fn ac_0014_08_fold() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &rework("rounds: 0")));
    sign_times(&c, "field", 5);
    touch(&c, FIELD);
    assert_eq!(c.rounds(Stage::Field), 5);
    let output = c.run(AUTHOR, &["examine", "strategy", "-y"], &reasons());
    assert!(output.code == 1 && output.stderr.contains("前の工程 field の審査が有効ではありません"));
    assert!(!c.exists(STRATEGY_RECORD));
}

#[test]
fn ac_0014_09_fold() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &SOLO.replace("[model, feature, verify, change]", "[feature]")));
    c.confirmed(&["field", "strategy"]);
    sign_times(&c, "model", 2);
    touch(&c, MODEL);
    let output = c.run(AUTHOR, &["examine", "feature", "-y"], &reasons());
    assert!(output.code == 1 && output.stderr.contains("前の工程 model は承認が要るので、一人で通す確認にはまとめられません"));
}

#[test]
fn ac_0014_10_fold() {
    // 流れは戦略設計のファイル。機能仕様の確認に model をまとめると、機能仕様に入らない流れも調べる
    let c = Confirming::new(&full_project());
    c.confirmed(&["field"]);
    sign_times(&c, "strategy", 2);
    sign_times(&c, "model", 2);
    let flow = "spec/flows/FLOW-0001.yaml";
    c.0.write(flow, c.0.read(flow) + "# コミットしていない変更\n");
    assert!(!c.with(|p| p.files_of(&bundle("feature"))).contains(&flow.to_string()));
    for name in ["model", "feature"] {
        let output = c.run(APPROVER, &["approve", name, "-y"], &reasons());
        assert!(output.code == 1 && output.stderr.contains(&format!("{flow} にコミットしていない変更があります")));
    }
}

/// field を 2 回確認して失効し、strategy は書いてあるが記録が無い案件。
fn before_folding() -> Confirming {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &rework("rounds: 2")));
    sign_times(&c, "field", 2);
    touch(&c, FIELD);
    c
}

#[test]
fn ac_0014_45_fold() {
    let c = before_folding();
    assert_eq!(c.run(APPROVER, &["approve", "model", "-y"], &reasons()).code, 0);
    assert!(c.exists(FIELD_RECORD) && c.exists(MODEL_RECORD));
    let strategy = record(&c, Examination, "strategy");
    assert_eq!((strategy.round, strategy.via.as_str()), (1, "model"));
}

#[test]
fn ac_0014_46_fold() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &format!("{SOLO}  rework: {{ rounds: 2 }}\n")));
    c.confirmed(&["field", "strategy"]);
    sign_times(&c, "model", 2);
    touch(&c, MODEL);
    assert_eq!(c.reviewed("feature", "").code, 0);
    assert!(!c.exists("spec/reviews/model.yaml"));
    assert_eq!(c.run(AUTHOR, &["examine", "feature", "-y"], &reasons()).code, 0);
    assert_eq!(record(&c, Examination, "model").via, "feature");
    assert!(c.is_valid("feature"));
}

#[test]
fn ac_0014_55_fold() {
    let c = before_folding();
    c.settle(&["strategy"]);
    assert_eq!((c.points("field").len(), c.points("model").len()), (0, 0));
    let output = c.run(APPROVER, &["approve", "model", "-y"], "");
    assert_eq!(output.code, 0);
    let want = "\n■ まとめて確認する前の工程（確認した回数が目安に達しているので、この確認にまとめます）
  - field（これまで 2 回確認した。まとめても回数は増えない）
  - strategy（これまで 0 回確認した。まとめても回数は増えない）
";
    assert!(output.stdout.contains(&format!("\n{want}")));
    let last = "記録しました：spec/examinations/field.yaml・spec/examinations/strategy.yaml・spec/approvals/model.yaml（この記録をコミットしてください。model は見直しの後 1 回目）";
    assert_eq!(last_line(&output.stdout), last);
}

#[test]
fn ac_0014_11_propose() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &rework("rounds: 2")));
    sign_times(&c, "field", 1);
    let second = limits(&c, "field", &[]);
    assert!(!is_over(line(&second, "見直しの後 2 回目")) && !second.iter().any(|line| is_over(line)));
    sign_times(&c, "field", 1);
    assert_eq!(limits(&c, "field", &[])[0], "[目安を超えた] field を確認するのは、見直しの後 3 回目（目安 2 回まで）");
}

#[test]
fn ac_0014_12_propose() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &rework("max_stages: 3")));
    let two = limits(&c, "model", &[Stage::Strategy]);
    assert!(!is_over(line(&two, "1 回の確認に入る工程：2 工程")));
    let three = limits(&c, "model", &[Stage::Field, Stage::Strategy]);
    assert!(is_over(line(&three, "1 回の確認に入る工程：3 工程")));
}

/// field.yaml を old 行にして確認した後、先頭の removed 行を added 行に置き換えたときの、差分の行。
fn difference(old: usize, removed: usize, added: usize) -> String {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &rework("diff_percent: 20")));
    let comments = |count: usize, text: &str| (0..count).map(|i| format!("# {text}{i}\n")).collect::<String>();
    let own = c.0.read(FIELD);
    let rest = own.clone() + &comments(old - removed - own.lines().count(), "同じ行");
    c.commit(FIELD, &(comments(removed, "前の行") + &rest));
    c.signed(Examination, "field", AUTHOR, AT);
    c.commit(FIELD, &(comments(added, "新しい行") + &rest));
    line(&limits(&c, "field", &[]), DIFF).to_string()
}

#[test]
fn ac_0014_13_propose() {
    let under = difference(91, 10, 9);
    assert!(!is_over(&under) && under.contains("（19 行 / 100 行。"));
    let over = difference(90, 10, 10);
    assert!(is_over(&over) && over.contains("（20 行 / 100 行。"));
}

fn share(count: usize, total: usize) -> Share {
    Share { count, total }
}

/// 回数と変更の量を渡して調べる。
fn check(harness: &str, round: i64, stages: usize, amount: ChangeAmount) -> Vec<String> {
    let model = bundle("model");
    let stages = vec![model.clone(); stages];
    let limits = Limits::of(&SpecProject::new().with("spec/harness.yaml", harness).spec());
    let checked = ConfirmingStage { bundle: &model, round, stages: &stages, amount: Some(amount) }.check(&limits);
    let lines = checked.iter().map(|limit| limit.line()).collect();
    println!("実際: 目安={limits:?} 行={lines:#?}");
    lines
}

fn amount(lines: Share, elements: Share, features: Share) -> ChangeAmount {
    ChangeAmount { lines, elements, features, changed_elements: vec![] }
}

#[test]
fn ac_0014_14_propose() {
    let over = check(HARNESS, 3, 3, amount(share(20, 100), share(1, 10), share(1, 2)));
    assert_eq!((over.len(), over.iter().filter(|line| is_over(line)).count()), (5, 5));
    let under = check(HARNESS, 2, 2, amount(share(199, 1000), share(99, 1000), share(49, 100)));
    assert_eq!((under.len(), under.iter().filter(|line| is_over(line)).count()), (5, 0));
    assert_eq!(check(&rework(ALL_ZERO), 9, 9, amount(share(1, 1), share(1, 1), share(1, 1))), [""; 0]);
}

#[test]
fn ac_0014_15_propose() {
    let c = Confirming::new(&full_project());
    assert!(!limits(&c, "strategy", &[]).iter().any(|line| [DIFF, ELEMENTS, FEATURES].iter().any(|part| line.contains(part))));
    let mut signed = c.signed(Examination, "strategy", AUTHOR, AT);
    // 流れのブロブは git に無く、コンテキストの一覧は前回の記録に無い
    signed.files.retain(|f| f.path != MAP);
    signed.files[0].blob = "1".repeat(40);
    c.save(&signed);
    let total: usize = ["spec/flows/FLOW-0001.yaml", MAP].iter().map(|path| c.0.read(path).lines().count()).sum();
    let lines = limits(&c, "strategy", &[]);
    assert!(line(&lines, DIFF).contains(&format!("100%（{total} 行 / {total} 行。")));
}

#[test]
fn ac_0014_16_propose() {
    let project = full_project().with("spec/harness.yaml", &rework("rounds: 1")).with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Money", ""));
    let c = Confirming::new(&project);
    c.signed(Approval, "change:CHG-0001", APPROVER, AT);
    c.commit("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Money", "rollback: 戻す\n"));
    assert_eq!(limits(&c, "change:CHG-0001", &[]), [""; 0]);
    let output = c.run(APPROVER, &["approve", "change:CHG-0001", "-y"], &reasons());
    assert!(output.code == 0 && !output.stdout.contains("■ 確認の回数と変更の量") && !output.stdout.contains("sdh restart"));
}

/// 集約 count 個を持つ model.yaml。
fn model_of(context: &str, count: usize) -> String {
    let aggregates: String = (1..=count).map(|i| format!("  - {{ name: {}{i} }}\n", context.to_uppercase())).collect();
    format!("format: sdh/model@1\ncontext: {context}\naggregates:\n{aggregates}")
}

#[test]
fn ac_0014_47_propose() {
    for (before, want, over) in [(7, "（1 / 10。", true), (8, "（1 / 11。", false)] {
        // コンテキスト 1 つと流れ 1 つのほかは集約
        let c = Confirming::new(&full_project().with("spec/harness.yaml", &rework("root_percent: 10")).with(MODEL, &model_of("main", before)));
        c.signed(Approval, "model", APPROVER, AT);
        c.commit(MODEL, &model_of("main", before + 1));
        let lines = limits(&c, "model", &[]);
        let elements = line(&lines, ELEMENTS);
        assert!(elements.contains(want));
        assert_eq!(is_over(elements), over);
    }
}

/// コンテキスト a と b に触れる機能仕様が、合わせて 4 件ある案件。touching_a は a に触れる数。
fn four_features(touching_a: usize) -> SpecProject {
    let project = SpecProject::new()
        .with("spec/harness.yaml", &rework("feature_percent: 50"))
        .with(FIELD, "format: sdh/field@1\ncontexts: [a, b]\nlaws: [builtin/*]\n")
        .with(MAP, "format: sdh/context-map@1\ncontexts:\n  - name: a\n  - name: b\n")
        .with("spec/contexts/a/model.yaml", &model_of("a", 1))
        .with("spec/contexts/b/model.yaml", &model_of("b", 1));
    (1..=4).fold(project, |project, i| {
        let id = format!("FEAT-000{i}");
        let element = if i <= touching_a { "A1" } else { "B1" };
        project.feature(&id, "").replacing(&format!("spec/features/{id}.yaml"), "rationale: r", &format!("rationale: r, touches: {{ elements: [{element}] }}"))
    })
}

#[test]
fn ac_0014_48_propose() {
    for (touching, want, over) in [(2, "（2 / 4。", true), (1, "（1 / 4。", false)] {
        let c = Confirming::new(&four_features(touching));
        c.signed(Approval, "model", APPROVER, AT);
        touch(&c, "spec/contexts/a/model.yaml");
        let lines = limits(&c, "model", &[]);
        let features = line(&lines, FEATURES);
        assert!(features.contains(want));
        assert_eq!(is_over(features), over);
    }
}

#[test]
fn ac_0014_49_propose() {
    let c = Confirming::new(&full_project());
    let flow = "spec/flows/FLOW-0002.yaml";
    let lines_of = |path: &str| c.0.read(path).lines().count();
    let kept = lines_of(MAP) + lines_of("spec/flows/FLOW-0001.yaml");
    c.0.write(flow, c.0.read("spec/flows/FLOW-0001.yaml").replace("FLOW-0001", "FLOW-0002") + &"# 注\n".repeat(5));
    c.commit(MAP, &(c.0.read(MAP) + &"# 注\n".repeat(90 - kept)));
    assert_eq!(lines_of(flow), 10);
    c.signed(Examination, "strategy", AUTHOR, AT);
    c.0.remove(flow);
    c.commit_as(AUTHOR);
    let lines = limits(&c, "strategy", &[]);
    assert!(line(&lines, DIFF).contains("（10 行 / 100 行。"));

    // model の記録が無ければ、model だけに入るファイル（field.yaml など）は数えない
    let c = Confirming::new(&full_project());
    c.signed(Approval, "feature", APPROVER, AT);
    let own: usize = [MODEL, FEATURE].iter().map(|path| c.0.read(path).lines().count()).sum();
    touch(&c, FEATURE);
    let lines = limits(&c, "feature", &[Stage::Model]);
    assert!(line(&lines, DIFF).contains(&format!("（1 行 / {} 行。", own + 1)));
}

#[test]
fn ac_0014_56_propose() {
    let lines = check(&rework("diff_percent: 20, root_percent: 10"), 1, 1, amount(share(39, 200), share(1, 11), share(0, 1)));
    assert_eq!(line(&lines, DIFF), "[目安の内] 前回の確認からの差分：20%（39 行 / 200 行。目安 20%）");
    let elements = line(&lines, ELEMENTS);
    assert!(elements.starts_with("[目安の内] ") && elements.contains("9%（1 / 11。目安 10%）"));
}

#[test]
fn ac_0014_57_propose() {
    // 前回の要素：コンテキスト 2 つ・流れ 1 つ・集約 6 個
    let billing = "spec/contexts/billing/model.yaml";
    let touching = |id: &str, element: &str| format!("format: sdh/feature@1\nid: {id}\ntitle: t\nrequirements:\n  - {{ id: REQ-{0}-01, ears: e, rationale: r, touches: {{ elements: [{element}] }} }}\nacceptance: []\n", &id[5..]);
    let project = full_project()
        .replacing(FIELD, "contexts: [main]", "contexts: [main, billing]")
        .with(MAP, "format: sdh/context-map@1\ncontexts:\n  - name: main\n  - name: billing\n")
        .with(billing, "format: sdh/model@1\ncontext: billing\naggregates:\n  - { name: Fee }\n  - { name: Payment }\n  - { name: Refund }\n  - { name: Account }\n  - { name: Notice }\n")
        .with("spec/features/FEAT-0002.yaml", &touching("FEAT-0002", "Fee"))
        .with("spec/features/FEAT-0003.yaml", &touching("FEAT-0003", "Refund"))
        .with("spec/features/FEAT-0004.yaml", &touching("FEAT-0004", "Loan"));
    let c = Confirming::new(&project);
    let files = c.with(|p| p.files_of(&bundle("model")));
    let lines: usize = files.iter().map(|path| c.0.read(path).lines().count()).sum();
    // 変更の前を 80 行、後を 100 行にする
    c.commit(FIELD, &(c.0.read(FIELD) + &"# 注\n".repeat(80 - lines)));
    c.confirmed(&["field", "strategy", "model"]);
    c.commit(billing, &(c.0.read(billing) + "  - { name: Invoice }\n" + &"# 注\n".repeat(19)));
    let output = c.run(APPROVER, &["approve", "model"], "n\n");
    let want = "
■ 確認の回数と変更の量
  [目安の内] model を確認するのは、見直しの後 2 回目（目安 2 回まで）
  [目安の内] 1 回の確認に入る工程：1 工程（model。目安 3 工程以上で提案）
  [目安を超えた] 前回の確認からの差分：20%（20 行 / 100 行。目安 20%）
  [目安を超えた] 主要な要素（コンテキスト・集約・流れ）の追加・削除：10%（1 / 10。目安 10%）：集約 billing/Invoice
  [目安を超えた] 変わったファイルに触れる機能仕様：50%（2 / 4。目安 50%）
  → 目安を超えています。このまま確認するほかに、工程を一から見直すこともできます（sdh restart model --reason <理由>。直しの起点は model。別の工程からも始められる）。見直すと、その工程から後の回数は 0 になります
";
    assert!(output.stdout.contains(&format!("\n{want}")));
}

#[test]
fn ac_0014_58_propose() {
    let shown = |limits: &str| {
        let c = Confirming::new(&full_project().with("spec/harness.yaml", &rework(limits)));
        c.confirmed(&["field", "strategy", "model"]);
        touch(&c, MODEL);
        let output = c.run(APPROVER, &["approve", "model", "-y"], "");
        assert_eq!(output.code, 0);
        output.stdout
    };
    let without_rounds = shown("rounds: 0");
    let (_, section) = without_rounds.split_once("■ 確認の回数と変更の量\n").expect("見出しが無い");
    let lines: Vec<String> = section.lines().take_while(|line| !line.is_empty()).map(|line| line.trim_start().to_string()).collect();
    assert!(!lines.iter().any(|line| line.contains("を確認するのは、見直しの後")));
    for part in ["1 回の確認に入る工程", DIFF, ELEMENTS, FEATURES] {
        line(&lines, part);
    }
    assert!(!shown(ALL_ZERO).contains("■ 確認の回数と変更の量"));
}

#[test]
fn ac_0014_59_propose() {
    // 前回の要素：コンテキスト 7 つと流れ 1 つ
    let map = |names: &[&str]| format!("format: sdh/context-map@1\ncontexts:\n{}", names.iter().map(|n| format!("  - name: {n}\n")).collect::<String>());
    let before = ["main", "c1", "c2", "c3", "c4", "c5", "c6"];
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &rework("root_percent: 10")).with(MAP, &map(&before)));
    c.signed(Examination, "strategy", AUTHOR, AT);
    c.0.write("spec/flows/FLOW-0002-B.yaml", c.0.read("spec/flows/FLOW-0001.yaml").replace("FLOW-0001", "FLOW-0002-B"));
    c.commit(MAP, &map(&[&before[..], &["b"]].concat()));
    let lines = limits(&c, "strategy", &[]);
    let want = "[目安を超えた] 主要な要素（コンテキスト・集約・流れ）の追加・削除：20%（2 / 10。目安 10%）：コンテキスト b・流れ FLOW-0002-B";
    assert_eq!(line(&lines, ELEMENTS), want);
}

#[test]
fn ac_0014_17_restart() {
    let c = Confirming::new(&full_project());
    for name in ["field", "strategy", "model"] {
        sign_times(&c, name, 2);
    }
    let before = c.records();
    assert_eq!(c.run(APPROVER, &["restart", "strategy", "--reason", "境界の見直し"], "y\n").code, 0);
    let written = c.0.read(RESTARTS);
    println!("実際: {RESTARTS}={written}");
    let head = format!("format: sdh/restarts@1\nrestarts:\n    - from: strategy\n      reason: 境界の見直し\n      by: {APPROVER}\n      at: \"");
    assert!(written.starts_with(&head));
    assert_eq!(c.all_rounds(), [2, 0, 0, 0, 0]);
    let kept: Vec<_> = c.records().into_iter().filter(|(path, _)| path != RESTARTS).collect();
    assert_eq!(kept, before);
}

#[test]
fn ac_0014_18_restart() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field", "strategy"]);
    touch(&c, MAP);
    assert!(c.is_valid("field") && !c.is_valid("strategy"));
    assert_eq!(c.run(AUTHOR, &["restart", "--reason", "x"], "y\n").code, 0);
    assert!(c.0.read(RESTARTS).contains("from: strategy\n"));
}

#[test]
fn ac_0014_19_restart() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field", "strategy", "model", "feature", "verify"]);
    let output = c.run(AUTHOR, &["restart", "--reason", "x"], "y\n");
    assert!(output.code == 2 && output.stderr.contains("すべての工程が確認済みなので、直しの起点がありません"));
}

#[test]
fn ac_0014_20_restart() {
    let c = Confirming::new(&full_project());
    let change = ["restart", "--reason", "x", "change:CHG-0001"];
    for args in [&["restart", "field"][..], &["restart", "--reason", "", "field"], &["restart", "--reason", "x", "field", "model"], &change] {
        let output = c.run(AUTHOR, args, "y\n");
        assert_eq!(output.code, 2);
        let names = "見直し始める工程は field・strategy・model・feature・verify のどれかです";
        assert_eq!(output.stderr.contains(names), args == change);
    }
    assert_eq!(c.records(), []);
}

#[test]
fn ac_0014_21_restart() {
    let c = Confirming::new(&full_project());
    assert_eq!(c.run(AUTHOR, &["restart", "field", "--reason", "x"], "y\n").code, 0);
    let before = c.records();
    let output = c.run(AUTHOR, &["restart", "field", "--reason", "x"], "n\n");
    assert!(output.code == 1 && output.stdout.ends_with("やめました\n"));
    assert_eq!(c.records(), before);
}

#[test]
fn ac_0014_22_restart() {
    let c = Confirming::new(&full_project());
    let written = "format: sdh/restarts@9\nrestarts: []\n";
    c.0.write(RESTARTS, written);
    let output = c.run(AUTHOR, &["restart", "field", "--reason", "x"], "y\n");
    assert!(output.code == 2 && output.stderr.contains(RESTARTS));
    assert_eq!(c.0.read(RESTARTS), written);
}

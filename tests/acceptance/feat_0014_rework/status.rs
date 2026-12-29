//! sdh status：工程の状態・まとめる確認・任せ方・一人で通す条件・変更要求と観測記録・お知らせ。

use std::cell::Cell;
use std::io::Cursor;

use sdh::confirmation::domain::panel::PANEL_BY;
use sdh::confirmation::presentation::console::Console;
use sdh::verdict::domain::confirmed::SignoffKind::{Approval, Examination};

use super::{AT, FIELD, SOLO, rework, sign_times, touch};
use crate::support::confirming::*;
use crate::support::spec_project::SpecProject;
use crate::support::{Workspace, enter, strings};

const STAGES: [&str; 5] = ["field", "strategy", "model", "feature", "verify"];
const DELEGATIONS: &str = "spec/delegations.yaml";
const RESTART: &str = "sdh restart";
const LATER: &str = "2026-02-01T00:00:00Z";

/// sdh status の標準出力。どの状態でも、終了コードは 0。
fn status(w: &Workspace) -> String {
    let output = enter(&["status", "--root", w.path().to_str().unwrap()], "");
    println!("実際: 終了コード={} 標準エラー={}\n{}", output.code, output.stderr, output.stdout);
    assert_eq!((output.code, output.stderr.as_str()), (0, ""));
    output.stdout
}

/// part を含む、ただ 1 つの行。
#[track_caller]
fn line<'a>(shown: &'a str, part: &str) -> &'a str {
    let found: Vec<&str> = shown.lines().filter(|line| line.contains(part)).collect();
    assert_eq!(found.len(), 1, "「{part}」の行");
    found[0]
}

/// 「次にすること」の内容。
fn next(shown: &str) -> &str {
    line(shown, "次にすること：").strip_prefix("次にすること：").unwrap()
}

/// 工程の行の、工程の名前。最初の空行までが工程の行。
fn stage_names(shown: &str) -> Vec<&str> {
    shown.lines().take_while(|line| !line.is_empty()).map(|line| line.split_whitespace().next().unwrap()).collect()
}

/// 見出しの下の、字下げした行。
fn below<'a>(shown: &'a str, heading: &str) -> Vec<&'a str> {
    let after = shown.lines().skip_while(|line| !line.starts_with(heading)).skip(1);
    after.take_while(|line| line.starts_with("  ")).map(str::trim).collect()
}

/// すべての工程を確認した案件。
fn all_confirmed(project: &SpecProject) -> Confirming {
    let c = Confirming::new(project);
    c.confirmed(&STAGES);
    c
}

/// ストーリー STORY-0001 の作業を、日時 at に AI に任せた記録。
fn entrust(c: &Confirming, at: &str) {
    c.0.write(DELEGATIONS, format!("format: sdh/delegations@1\ndelegations:\n  - {{ story: STORY-0001, cycle: new, by: {APPROVER}, at: \"{at}\" }}\n"));
}

#[test]
fn ac_0014_23_status() {
    let shown = status(&Confirming::new(&full_project()).0);
    assert_eq!(stage_names(&shown), STAGES);
    for row in shown.lines().take(5) {
        assert!(row.contains("：まだ") && row.contains("確認した回数：見直しの後 0 回"), "{row}");
    }
    assert_eq!(next(&shown), "field の審査（sdh examine field）");
}

#[test]
fn ac_0014_24_status() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field"]);
    touch(&c, FIELD);
    let shown = status(&c.0);
    let row = shown.lines().next().unwrap();
    assert!(row.starts_with("field ") && row.contains("審査：失効（") && row.contains(FIELD), "{row}");
}

#[test]
fn ac_0014_25_status() {
    let c = all_confirmed(&full_project());
    assert_eq!(next(&status(&c.0)), "すべての工程が確認済みです");
    // 変更要求は、確認済みの工程の内容を変えない
    c.commit("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Loan", ""));
    assert_eq!(next(&status(&c.0)), "change:CHG-0001 の承認（sdh approve change:CHG-0001）");
}

#[test]
fn ac_0014_26_status() {
    let c = Confirming::new(&full_project().with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Loan", "")));
    let shown = status(&c.0);
    assert!(next(&shown).starts_with("field の審査"));
    assert_eq!(below(&shown, "工程の順と別に、いつでもできること"), ["change:CHG-0001 の承認（sdh approve change:CHG-0001）"]);
}

#[test]
fn ac_0014_27_status() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field"]);
    let before = c.0.files();
    assert_eq!(status(&c.0), status(&c.0));
    assert_eq!(c.0.files(), before);
}

/// field を 2 回確認した後に失効させる。
fn field_twice(c: &Confirming, at: &str) {
    for _ in 0..2 {
        c.signed(Examination, "field", APPROVER, at);
    }
    touch(c, FIELD);
}

#[test]
fn ac_0014_28_statusfold() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["strategy"]);
    field_twice(&c, AT);
    let shown = status(&c.0);
    let fold = line(&shown, "確認の回数：");
    assert!(fold.contains("field の修正は、model の確認にまとめられます（sdh approve|examine model）"), "{fold}");
}

#[test]
fn ac_0014_29_statusfold() {
    let c = all_confirmed(&full_project());
    field_twice(&c, LATER);
    assert!(status(&c.0).contains("field の修正は、verify の確認にまとめられます"));
}

#[test]
fn ac_0014_30_statusfold() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", &rework("rounds: 1, diff_percent: 0, root_percent: 0, feature_percent: 0")));
    c.confirmed(&["field", "strategy"]);
    sign_times(&c, "model", 1);
    sign_times(&c, "feature", 1);
    touch(&c, MODEL);
    let shown = status(&c.0);
    assert!(shown.contains("見直しの提案（") && shown.contains("sdh restart model --reason"));
    // 委任が有効なら、人が見直したいときの方法だけを添えて、確認して進む
    entrust(&c, LATER);
    let shown = status(&c.0);
    assert!(shown.contains("見直さずにこのまま確認して進みます") && !shown.contains("見直しの提案"));
    let restart = line(&shown, RESTART);
    assert!(restart.starts_with("  人が見直したいときは：sdh delegate --revoke でやめてから sdh restart"), "{restart}");
}

#[test]
fn ac_0014_31_statusdelegate() {
    let c = Confirming::new(&full_project());
    let how = |c: &Confirming| line(&status(&c.0), "審査・承認の任せ方：").to_string();
    assert_eq!(how(&c), "審査・承認の任せ方：人が都度行う");
    entrust(&c, AT);
    let active = how(&c);
    assert!(["AI の合議", "STORY-0001", "sdh delegate --revoke"].iter().all(|part| active.contains(part)), "{active}");
    let c = all_confirmed(&full_project());
    entrust(&c, AT);
    let used = how(&c);
    assert!(used.contains("人が都度行う") && used.contains("の委任は使い終わりました"), "{used}");
}

#[test]
fn ac_0014_32_statusdelegate() {
    let c = Confirming::new(&full_project());
    entrust(&c, AT);
    let shown = status(&c.0);
    assert!(next(&shown).starts_with("field の AI の合議") && next(&shown).contains("sdh panel --from"));
}

#[test]
fn ac_0014_33_statusdelegate() {
    let c = Confirming::new(&full_project());
    c.signed(Examination, "field", PANEL_BY, AT);
    assert!(line(&status(&c.0), "AI の合議で確認した").starts_with("field "));
}

#[test]
fn ac_0014_34_statussolo() {
    let model = |context: &str| format!("format: sdh/model@1\ncontext: {context}\n");
    let map = "format: sdh/context-map@1\ncontexts:\n  - name: a\n  - name: b\n";
    let project = SpecProject::new()
        .with("spec/harness.yaml", SOLO)
        .with(FIELD, "format: sdh/field@1\ncontexts: [a, b]\n")
        .with("spec/strategic/context-map.yaml", map)
        .with("spec/contexts/a/model.yaml", &model("a"))
        .with("spec/contexts/b/model.yaml", &model("b"));
    let shown = status(&Confirming::new(&project).0);
    let blocked = below(&shown, "一人で通せない工程成果物");
    assert!(blocked.len() == 1 && blocked[0].starts_with("model：") && blocked[0].contains("2 個のコンテキストにまたがる（上限 1）"), "{blocked:?}");
}

#[test]
fn ac_0014_35_statussolo() {
    let c = Confirming::new(&full_project().with("spec/harness.yaml", SOLO).with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "FEAT-0001", "")));
    c.confirmed(&["field", "strategy", "model"]);
    c.signed(Examination, "feature", AUTHOR, LATER);
    let shown = status(&c.0);
    assert!(shown.contains("一人で通した工程成果物：1 件（feature）"));
    assert!(shown.contains("不備の訂正（cause: correction）の変更要求が出ているもの：1 件：feature（CHG-0001）"));
}

#[test]
fn ac_0014_36_statussolo() {
    assert!(!status(&all_confirmed(&full_project()).0).contains("一人で通"));
    assert!(!status(&Confirming::new(&full_project()).0).contains("一人で通せない"));
}

#[test]
fn ac_0014_37_statuschange() {
    let no_cause = change("CHG-0002", "Loan", "").replace("cause: correction\n", "");
    let project = full_project().with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "main", "")).with("spec/changes/CHG-0002.yaml", &no_cause);
    let shown = status(&Confirming::new(&project).0);
    for want in [
        "不備の訂正（cause: correction）の変更要求：1 件（CHG-0001）",
        "工程ごと：2 戦略設計 1 件",
        "要素ごと：main 1 件",
        "原因の種類（cause）が無い変更要求 1 件は、数えていません",
    ] {
        assert!(shown.contains(want), "{want}");
    }
}

#[test]
fn ac_0014_38_statuschange() {
    let no_cause = change("CHG-0001", "main", "").replace("cause: correction\n", "");
    assert!(!status(&Confirming::new(&full_project().with("spec/changes/CHG-0001.yaml", &no_cause)).0).contains("不備の訂正"));
}

#[test]
fn ac_0014_39_statuschange() {
    let shown = |project: SpecProject| status(&Confirming::new(&project).0);
    let one = shown(full_project().with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "Money, Loan", "")));
    assert_eq!(line(&one, "工程ごと：").trim(), "工程ごと：3 戦術設計 1 件");
    assert_eq!(line(&one, "要素ごと：").trim(), "要素ごと：Loan 1 件、Money 1 件");
    let two = full_project()
        .with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "FEAT-0001, Money, Loan", ""))
        .with("spec/changes/CHG-0002.yaml", &change("CHG-0002", "main, Money", ""));
    let two = shown(two);
    assert_eq!(line(&two, "工程ごと：").trim(), "工程ごと：2 戦略設計 1 件、3 戦術設計 2 件、4 機能仕様 1 件");
    assert_eq!(line(&two, "要素ごと：").trim(), "要素ごと：Money 2 件、FEAT-0001 1 件、Loan 1 件、main 1 件");
}

/// 観測記録 ids がある案件。OBS-0003 は、通しの約束に関わらせる。
fn observed(ids: &[&str], related: &str) -> SpecProject {
    let mut project = full_project();
    project.remove("spec/observations/OBS-0001.yaml");
    let flow = "format: sdh/flow@1\nid: FLOW-0001\ntitle: t\ncarries: Money\nsteps: [{ context: main }]\nend_to_end:\n  - { id: E2E-0001, statement: s, rationale: r }\n";
    ids.iter().fold(project.with("spec/flows/FLOW-0001.yaml", flow), |project, id| {
        let relates_to = if *id == related { "relates_to: [E2E-0001]\n" } else { "" };
        project.with(&format!("spec/observations/{id}.yaml"), &format!("format: sdh/observation@1\nid: {id}\ntitle: 件名\nsource: 窓口\n{relates_to}"))
    })
}

const UNCLAIMED: &str = "どの変更要求の出典（sources）にもなっていない観測記録";

#[test]
fn ac_0014_40_statuschange() {
    let claims = change("CHG-0001", "main", "").replace("[OBS-0001]", "[OBS-0002]");
    let project = observed(&["OBS-0002", "OBS-10000", "OBS-0003"], "OBS-0003").with("spec/changes/CHG-0001.yaml", &claims);
    let shown = status(&Confirming::new(&project).0);
    assert_eq!(below(&shown, UNCLAIMED), ["OBS-0003 件名（通しの約束 E2E-0001 に関わる）", "OBS-10000 件名"]);
}

#[test]
fn ac_0014_41_statuschange() {
    let project = full_project().with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "main", ""));
    assert!(!status(&Confirming::new(&project).0).contains("観測記録"));
}

#[test]
fn ac_0014_54_statuschange() {
    let shown = status(&Confirming::new(&observed(&["OBS-0001-SLOW", "OBS-0002-ERROR", "OBS-0003"], "")).0);
    assert_eq!(below(&shown, UNCLAIMED), ["OBS-0003 件名", "OBS-0001-SLOW 件名", "OBS-0002-ERROR 件名"]);
}

#[test]
fn ac_0014_60_time_order() {
    let ids = ["OBS-0X54G1A9", "OBS-12345678", "OBS-0X54G1A8", "OBS-0003", "OBS-0X54G1AA-SLOW", "OBS-0002-V2", "OBS-0001-ERROR"];
    let shown = status(&Confirming::new(&observed(&ids, "")).0);
    let want = ["OBS-0003", "OBS-0X54G1A8", "OBS-0X54G1A9", "OBS-12345678", "OBS-0001-ERROR", "OBS-0002-V2", "OBS-0X54G1AA-SLOW"];
    assert_eq!(below(&shown, UNCLAIMED), want.map(|id| format!("{id} 件名")));
}

#[test]
fn ac_0014_42_statusnotice() {
    const TRACKED: &str = "git に入っている音声";
    assert!(!status(&Confirming::new(&full_project()).0).contains(TRACKED));
    for path in ["demo/audio/a.wav", "demo/audio/x/a.mp3", ".sdh/explain/audio/a.wav", ".sdh/explain/audio/a.mp3"] {
        let c = Confirming::new(&full_project());
        c.0.write(path, "音声");
        assert!(!status(&c.0).contains(TRACKED), "git に入れる前");
        c.0.git(&["add", "-f", path]);
        assert!(status(&c.0).contains(&format!("{TRACKED}：1 件（{path} など）")));
    }
}

#[test]
fn ac_0014_43_statusnotice() {
    let c = Confirming::new(&full_project());
    let before = status(&c.0);
    c.0.write("spec/approvals/feature-FEAT-0001.yaml", "x").write("spec/approvals/verify-FEAT-0001.yaml", "x");
    let shown = status(&c.0);
    let notice = line(&shown, "前のバージョンの、機能ごとの審査・承認の記録は使いません");
    assert!(notice.ends_with("：spec/approvals/feature-FEAT-0001.yaml・spec/approvals/verify-FEAT-0001.yaml"));
    let rows = |shown: &str| shown.lines().take(5).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(rows(&shown), rows(&before));
}

/// 機能仕様がストーリー STORY-0001 に応える案件。
fn with_story() -> SpecProject {
    full_project().feature("FEAT-0002", "stories: [STORY-0001]\n")
}

#[test]
fn ac_0014_44_statusnotice() {
    let shown = status(&all_confirmed(&with_story()).0);
    assert!(below(&shown, "デモ（").contains(&"STORY-0001 のストーリーのデモがまだありません（demo/story-STORY-0001.yaml）"));
}

#[test]
fn ac_0014_50_status() {
    let mut project = full_project();
    project.remove(FEATURE);
    let c = Confirming::new(&project);
    assert_eq!(stage_names(&status(&c.0)), ["field", "strategy", "model"]);
    c.confirmed(&["strategy", "model"]);
    field_twice(&c, AT);
    let shown = status(&c.0);
    assert_eq!(stage_names(&shown), ["field", "strategy", "model"]);
    assert!(shown.contains("field の修正は、model の確認にまとめられます"));
}

#[test]
fn ac_0014_51_statusnotice() {
    let story = |id: &str| format!("format: sdh/story@1\nid: {id}\ntitle: t\nas: a\nwant: w\nso_that: s\n");
    let shown = status(&Confirming::new(&full_project().with("spec/stories/STORY-0002.yaml", &story("STORY-0002"))).0);
    assert!(shown.lines().any(|line| line == "ストーリー：2 件（STORY-0001・STORY-0002。関連は sdh story tree で見られる）"));
    assert!(!status(&SpecProject::new().on_disk()).contains("ストーリー"));
}

#[test]
fn ac_0014_52_statusnotice() {
    const MISSING: &str = "製品のデモがまだありません（demo/product.yaml）";
    let c = all_confirmed(&full_project());
    assert!(below(&status(&c.0), "デモ（").contains(&MISSING));
    touch(&c, FEATURE);
    let shown = status(&c.0);
    assert!(line(&shown, "verify  ").contains("失効") && !shown.contains(MISSING));
}

#[test]
fn ac_0014_53_statusnotice() {
    const MISSING: &str = "CHG-0001 の変更点のデモがまだありません（demo/change-CHG-0001.yaml）";
    let path = "spec/changes/CHG-0001.yaml";
    let c = Confirming::new(&full_project().with(path, &change("CHG-0001", "main", "")));
    c.signed(Approval, "change:CHG-0001", APPROVER, AT);
    assert!(below(&status(&c.0), "デモ（").contains(&MISSING));
    touch(&c, path);
    let shown = status(&c.0);
    assert!(line(&shown, "change:CHG-0001  ").contains("失効") && !shown.contains(MISSING));
}

/// status は、人の端末かを尋ねない。
#[test]
fn ac_0012_17_terminal_status() {
    let c = Confirming::new(&full_project());
    let asked = Cell::new(0);
    let refuse = || {
        asked.set(asked.get() + 1);
        Err("人の端末ではない".to_string())
    };
    let (mut stdin, mut stdout, mut stderr) = (Cursor::new(b""), vec![], vec![]);
    let console = &mut Console { stdin: &mut stdin, stdout: &mut stdout, stderr: &mut stderr, check_human: &refuse };
    let code = sdh::entry::run(&strings(&["status", "--root", c.0.path().to_str().unwrap()]), console);
    println!("実際: 終了コード={code} 端末かを尋ねた回数={}", asked.get());
    assert_eq!((code, asked.get()), (0, 0));
}

const SCENE: &str = "scenes:\n  - title: 一覧\n    narration: 一覧を開く。\n";
const OLD_PRODUCT: &str = "demo/full.yaml";
const PRODUCT: &str = "demo/product.yaml";

/// デモの台本。head は種類などの項目。
fn script(head: &str, rest: &str) -> String {
    format!("format: sdh/demo@1\n{head}title: 貸出\n{rest}")
}

/// 音声を作らずに、デモの HTML を作る。
fn build_html(w: &Workspace, script_path: &str) {
    let output = enter(&["demo", "--root", w.path().to_str().unwrap(), "--no-voice", script_path], "");
    assert_eq!(output.code, 0, "{}", output.stderr);
}

/// sdh status の、デモの欄の行。
fn demo_lines(w: &Workspace) -> Vec<String> {
    below(&status(w), "デモ（").into_iter().map(str::to_string).collect()
}

/// 直すべき点の行が sdh status のデモの欄に出て、終了コードが 0 のままになること。
#[test]
fn ac_0020_35_problems_in_status() {
    let has_line = |w: &Workspace, part: &str| assert!(demo_lines(w).iter().any(|line| line.contains(part)), "{part}");

    let w = full_project().on_disk();
    w.write(OLD_PRODUCT, script("kind: full\n", SCENE));
    build_html(&w, OLD_PRODUCT);
    w.write(OLD_PRODUCT, script("kind: full\nsummary: 変えた\n", SCENE));
    has_line(&w, "demo/full.html が台本より古い");

    let story = "format: sdh/story@1\nid: STORY-0002\ntitle: t\nas: a\nwant: w\nso_that: s\n";
    let w = full_project().with("spec/stories/STORY-0002.yaml", story).feature("FEAT-0002", "stories: [STORY-0002]\n").on_disk();
    w.write(PRODUCT, script("kind: product\n", SCENE));
    has_line(&w, "STORY-0002 のスライドがありません");

    let w = full_project().on_disk();
    let path = "demo/story-STORY-0001-initial.yaml";
    let initial = script("kind: story\nstory: STORY-0001\nedition: initial\n", SCENE);
    w.write(path, &initial).init_git(AUTHOR).commit_all("初期版");
    w.write(path, format!("{initial}summary: 書き換えた\n"));
    has_line(&w, "初期版は書き直しません");

    let w = full_project().on_disk();
    w.write(PRODUCT, script("kind: product\n", SCENE));
    build_html(&w, PRODUCT);
    has_line(&w, "demo/product.yaml の音声が 2 件ありません");
}

#[test]
fn ac_0020_54_old_kind_in_status() {
    let w = full_project().on_disk();
    w.write(OLD_PRODUCT, script("kind: full\n", SCENE));
    let demos = demo_lines(&w);
    let moved = "demo/full.yaml：製品のデモの旧名です。kind: product にして demo/product.yaml へ移します";
    assert!(demos.iter().any(|line| line.starts_with(moved)));
    assert!(demos.iter().any(|line| line == "demo/full.html がありません（sdh demo demo/full.yaml で作る）"));
}

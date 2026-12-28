//! FEAT-0026-MIGRATE の受入テスト：移行の手順の文言と、手順が頼る sdh コマンドの動作。

use std::path::Path;

use sdh::foundation::domain::json::compact;
use sdh::procedure::domain::document::ProcedureDocument;
use sdh::specification::application::load::load;
use sdh::verdict::domain::confirmed::SignoffStatus;
use sdh::verdict::domain::finding::Severity;
use sdh::verdict::domain::report::Report;

use crate::feat_0017_gate::project::{denied, write_to};
use crate::support::code_project::{FIELD_FILE, code_project, go, go_tests, judged_against, judged_on_disk};
use crate::support::confirming::{Confirming, FEATURE, MODEL, change, collector, full_project};
use crate::support::judging::{checked, listed, messages, of_law};
use crate::support::spec_project::{SpecProject, real_ids};
use crate::support::{Output, Workspace, enter, repo_file};

const MIGRATE: &str = "skills/sdh-migrate/SKILL.md";
const RECORD: &str = "spec/detail/migration.md";
const MAP: &str = "spec/strategic/context-map.yaml";
const STAGES: [&str; 5] = ["field", "strategy", "model", "feature", "verify"];
/// 手順が、理由の記録の無い規則に書かせる文。
const NO_REASON: &str = "今のコードから：理由の記録は見つからない。";

fn skill(name: &str) -> ProcedureDocument {
    let path = format!("skills/{name}/SKILL.md");
    ProcedureDocument::parse(&path, &repo_file(&path))
}

/// 移行の手順の、見出し title の節の本文。
fn section(title: &str) -> String {
    section_of("sdh-migrate", title)
}

/// skill の、見出し title の節の本文。同じ深さか、より浅い見出しの前まで。
fn section_of(name: &str, title: &str) -> String {
    let doc = skill(name);
    let start = doc.headings.iter().find(|h| h.title == title).unwrap_or_else(|| panic!("{name} に「{title}」の節がありません"));
    let end = doc.headings.iter().find(|h| h.line > start.line && h.level <= start.level).map_or(usize::MAX, |h| h.line);
    doc.text.lines().skip(start.line).take(end - start.line - 1).collect::<Vec<_>>().join("\n")
}

/// words がすべて text にあることを確かめる。
#[track_caller]
fn has_all(place: &str, text: &str, words: &[&str]) {
    let absent: Vec<&&str> = words.iter().filter(|w| !text.contains(**w)).collect();
    println!("実際: {place} で探した文字列={words:?} 無いもの={absent:?}");
    assert!(absent.is_empty(), "{place} に無い: {absent:?}");
}

/// 移行の手順に、コードの書式で書いたコマンド。
fn commands() -> Vec<String> {
    skill("sdh-migrate").code_lines().into_iter().map(|l| l.text).collect()
}

fn status(w: &Workspace) -> Output {
    let output = enter(&["status", "--root", w.path().to_str().unwrap()], "");
    println!("実際: status の終了コード={} 標準エラー={}\n{}", output.code, output.stderr, output.stdout);
    output
}

fn errors(report: &Report) -> usize {
    report.findings.iter().filter(|f| f.severity == Severity::Error).count()
}

/// フォルダーの案件を、審査・承認の記録も集めて判定する。
fn judged_with_records(root: &Path) -> Report {
    let report = collector().judged(&load(root).unwrap_or_else(|_| panic!("spec/ がありません")), None).report;
    println!("実際: 指摘={:?}", report.findings.iter().map(|f| format!("{} {}", f.law, f.message)).collect::<Vec<_>>());
    report
}

// ---- REQ-0026-01-ENTRY

#[test]
fn ac_0026_01_header() {
    let header = skill("sdh-migrate").header().unwrap();
    let value = |key: &str| header.get(key).map(|v| v.value.trim().to_string());
    println!("実際: name={:?} user-invocable={:?} description={:?}", value("name"), value("user-invocable"), value("description"));
    assert_eq!((value("name").as_deref(), value("user-invocable")), (Some("sdh-migrate"), None));
    has_all("description", &value("description").unwrap(), &["既存", "sdh migrate"]);
}

#[test]
fn ac_0026_02_from_run() {
    let steps = section_of("sdh-run", "手順");
    // 移行へ進む分岐。次の番号の手順の前まで
    let start = steps.find("`sdh:sdh-migrate` を使います").expect("「手順」に sdh:sdh-migrate へ進む分岐がありません");
    let line = steps[..start].rfind('\n').map_or(0, |at| at + 1);
    let branch = steps[line..].split("\n2. ").next().unwrap();
    println!("実際: 分岐={branch}");
    has_all("sdh-run の分岐", branch, &["資料を持ち出したい・デモを見たいという頼みは除きます"]);
    let conditions: Vec<&str> = branch.lines().filter(|l| l.starts_with("     - ")).collect();
    assert_eq!(conditions.len(), 2);
    has_all("1 つ目の条件", conditions[0], &["設計", "機能仕様も", "審査・承認の記録も無く", "製品のコードがある", "了承を得てから"]);
    has_all("2 つ目の条件", conditions[1], &[RECORD, "「移行は終わった」と書いていない"]);
}

#[test]
fn ac_0026_03_no_spec() {
    let w = Workspace::empty();
    w.write("src/lending/loan.go", "package lending\n");
    let output = status(&w);
    assert_eq!(output.code, 2);
    has_all("sdh status", &(output.stdout + &output.stderr), &["spec/ がありません"]);
    has_all(MIGRATE, &repo_file(MIGRATE), &["spec/ がありません"]);
}

#[test]
fn ac_0026_22_foreign_spec() {
    let w = Workspace::empty();
    w.write("spec/loan_spec.rb", "describe Loan do\nend\n");
    let output = enter(&["init", "--root", w.path().to_str().unwrap()], "");
    println!("実際: init の終了コード={} 標準エラー={}", output.code, output.stderr);
    assert_ne!(output.code, 0);
    has_all("sdh init", &output.stderr, &["spec/ はもうあります"]);
    has_all("「始める前に」", &section("始める前に"), &["「spec/ はもうあります」", "ここで停止し", "人に伝える"]);
}

// ---- REQ-0026-02-STAGES

#[test]
fn ac_0026_04_order() {
    let steps = section("手順");
    let stages = ["story", "field", "strategy", "model", "feature", "implement", "verify", "demo"];
    let found = stages.map(|s| steps.find(&format!("sdh:sdh-{s}")).unwrap_or_else(|| panic!("sdh:sdh-{s} がありません")));
    println!("実際: 最初に出る位置={found:?}");
    assert!(found.is_sorted());
}

#[test]
fn ac_0026_05_gate() {
    let c = Confirming::new(&full_project().with("go.mod", "module m\n\ngo 1.22\n").with("src/main/domain/loan_test.go", "package domain\n"));
    let write = || denied(&enter(&["hook", "pre-tool-use"], &write_to("src/main/domain/loan_test.go").json(c.0.path())));
    let before = write();
    c.confirmed(&STAGES[..4]);
    let after = write();
    println!("実際: 承認の前={before:?} 後={after:?}");
    assert!(before.unwrap().contains("承認の有効な機能仕様がありません"));
    assert_eq!(after, None);
}

// ---- REQ-0026-03-WHOLE

#[test]
fn ac_0026_06_list_files() {
    let found: Vec<String> = commands().into_iter().filter(|c| c.starts_with("git ls-files")).collect();
    println!("実際: git ls-files={found:?}");
    assert!(!found.is_empty());
}

#[test]
fn ac_0026_07_unassigned() {
    const REASON: &str = "コンテキストの対応が無い";
    let unassigned = |project: &SpecProject| {
        let (_, json) = checked(project.on_disk().path());
        listed(&json, "unobserved").iter().map(compact).filter(|u| u.contains(REASON)).collect::<Vec<_>>()
    };
    let whole = code_project("[builtin/*]", &["go"], &["name: lending", "name: members"], &[])
        .replacing(FIELD_FILE, "include: [src/**]", "include: [src/lending/**, src/members/**]")
        .with("src/lending/domain/loan.go", &go("domain", &[], "type Loan struct{}\n"))
        .with("src/members/domain/member.go", &go("domain", &[], "type Member struct{}\n"));
    let part = code_project("[builtin/*]", &["go"], &["name: lending"], &[])
        .replacing(FIELD_FILE, "include: [src/**]", "include: [src/lending/**, src/members/**]")
        .with("src/lending/domain/loan.go", &go("domain", &[], "type Loan struct{}\n"))
        .with("src/members/domain/member.go", &go("domain", &[], "type Member struct{}\n"));
    let found = [unassigned(&part), unassigned(&whole)];
    println!("実際: 対応の無いコード={found:?}");
    assert_eq!(found.each_ref().map(Vec::len), [1, 0]);
    assert!(found[0][0].contains("src/members"));
    has_all(MIGRATE, &repo_file(MIGRATE), &[REASON]);
}

#[test]
fn ac_0026_20_entry_points() {
    has_all("「手順」", &section("手順"), &["外から呼ばれる所の一覧のすべてが、どれかの機能仕様に入っていることを確認します"]);
}

// ---- REQ-0026-04-KEEP

#[test]
fn ac_0026_08_diff() {
    let commands = commands();
    println!("実際: git のコマンド={:?}", commands.iter().filter(|c| c.starts_with("git ")).collect::<Vec<_>>());
    assert!(commands.iter().any(|c| c.starts_with("git diff --stat <始めたときのコミット>")));
    assert!(commands.iter().any(|c| c == "git status"));
}

#[test]
fn ac_0026_19_not_followed() {
    let ordered = repo_file("skills/sdh-implement/SKILL.md") + &repo_file("skills/sdh-verify/SKILL.md");
    let rows = skill("sdh-migrate").table_rows("移行では行わないこと");
    for (order, instead) in [("sdh:ui-reviewer", "行わない"), ("sdh wording --code", "行わない"), ("V9", "直さない"), ("sdh:code-reviewer", "仕様かテストを直す")] {
        let found: Vec<&Vec<String>> = rows.iter().filter(|r| r[0].contains(order)).collect();
        println!("実際: {order} が工程の手順にあるか={} 表の行={found:?}", ordered.contains(order));
        assert!(ordered.contains(order), "{order}");
        assert!(found.len() == 1 && found[0][1].starts_with(instead), "{order}");
    }
}

// ---- REQ-0026-05-ASIS

#[test]
fn ac_0026_09_both_ways() {
    let with = |relations: &[&str]| {
        code_project("[builtin/*]", &["go"], &["name: lending", "name: members"], relations)
            .with("src/lending/application/a.go", &go("application", &["src/members/domain"], "var _ = domain.X\n"))
            .with("src/lending/domain/x.go", &go("domain", &[], "var X = 1\n"))
            .with("src/members/application/a.go", &go("application", &["src/lending/domain"], "var _ = domain.X\n"))
            .with("src/members/domain/x.go", &go("domain", &[], "var X = 1\n"))
    };
    let both = ["id: REL-0001, downstream: lending, upstream: members", "id: REL-0002, downstream: members, upstream: lending"];
    let found = [&[][..], &both].map(|relations| of_law(&judged_on_disk(&with(relations)), "CONTEXT-BOUNDARY").into_iter().map(|f| f.severity).collect::<Vec<_>>());
    println!("実際: CONTEXT-BOUNDARY={found:?}");
    assert_eq!(found, [vec![Severity::Error; 2], vec![]]);
}

#[test]
fn ac_0026_10_mixed_layer() {
    let layered = code_project("[builtin/*]", &["go"], &["name: lending"], &[])
        .with("src/lending/domain/loan.go", &go("domain", &["src/lending/infrastructure"], "var _ = infrastructure.DB\n"))
        .with("src/lending/infrastructure/db.go", &go("infrastructure", &[], "var DB = 1\n"));
    let mixed = ["domain", "infrastructure"].into_iter().fold(
        layered.on_disk().read(FIELD_FILE),
        |field, layer| field.replace(&format!("layer: {layer} "), "layer: mixed "),
    );
    let first = judged_on_disk(&layered);
    let second = judged_on_disk(&layered.with(FIELD_FILE, &mixed).with(MAP, "format: sdh/context-map@1\ncontexts:\n  - { name: lending, layers: [mixed, application] }\n"));
    let found = [&first, &second].map(|r| (of_law(r, "LAYER-DIRECTION").len(), errors(r)));
    println!("実際: (LAYER-DIRECTION, エラー)={found:?}");
    assert_eq!(found, [(1, 1), (0, 0)]);
}

#[test]
fn ac_0026_18_not_hidden() {
    has_all("「コードが法則に合わないとき」", &section("コードが法則に合わないとき"), &["CONTEXT-BOUNDARY", "LAYER-DIRECTION", "観測記録", "そこで停止し", "検査範囲を狭めたり、法則の対象から除外したりしません"]);
}

// ---- REQ-0026-11-ENV

#[test]
fn ac_0026_23_env() {
    // 受入基準より広く見る：検証するテストを書く手順と、停止する指示が、それぞれの所にあること
    has_all("「手順」", &section("手順"), &["環境契約を検証するテスト", "sdh env attest", "今のコードと、ビルド・テスト・リリースの手順が、実際に頼っているものだけを書きます"]);
    has_all("「コードが法則に合わないとき」", &section("コードが法則に合わないとき"), &["ENV-ASSUMPTION", "書き換えて合格にせず", "確認し直す"]);
    let row = section("コードが法則に合わないとき").lines().find(|l| l.starts_with("| ENV-ASSUMPTION")).map(str::to_string);
    has_all("ENV-ASSUMPTION の行", &row.expect("ENV-ASSUMPTION の行がありません"), &["停止する"]);
    has_all("コードの書式のコマンド", &commands().join("\n"), &["sdh env attest"]);
}

// ---- REQ-0026-06-LINK

#[test]
fn ac_0026_11_comment() {
    const TEST: &str = "src/main/domain/overdue_test.go";
    let existing = "package domain\n\nimport \"testing\"\n\nfunc TestOverdue(t *testing.T) {}\n";
    let project = full_project()
        .replacing(FEATURE, "acceptance:\n", "acceptance:\n  - { id: AC@0001-02, requirement: REQ-0001-01, given: g, when: w, then: t }\n")
        .with("go.mod", "module m\n\ngo 1.22\n")
        .with("src/main/domain/a_test.go", &go_tests("domain", &["0001_01"]))
        .with(TEST, existing);
    let c = Confirming::new(&project);
    c.confirmed(&STAGES[..4]);
    let first = judged_with_records(c.0.path());
    c.0.write(TEST, existing.replace("func TestOverdue", &real_ids("// AC@0001-02\nfunc TestOverdue")));
    let second = judged_with_records(c.0.path());
    let found = [&first, &second].map(|r| messages(r, "AC-TEST"));
    println!("実際: AC-TEST={found:?}");
    assert_eq!(found[0].len(), 1);
    assert!(found[0][0].contains(&real_ids("受入基準 AC@0001-02 を確認するテストがありません")));
    assert_eq!(of_law(&first, "AC-TEST")[0].severity, Severity::Warning);
    assert!(found[1].is_empty());
}

// ---- REQ-0026-07-REASON

#[test]
fn ac_0026_12_one_question() {
    let one = |i: usize| format!("      - {{ id: INV-000{i}, statement: 規則 {i}, rationale: \"{NO_REASON}loan.go の {i} 行目にある\" }}\n");
    let model = format!(
        "format: sdh/model@1\ncontext: main\naggregates:\n  - name: Loan\n    invariants:\n{}value_objects:\n  - {{ name: Money }}\n",
        [1, 2, 3].map(one).concat()
    );
    let points = Confirming::new(&full_project().with(MODEL, &model)).points("model");
    let of = |rule: &str| points.iter().filter(|p| p.key.rule() == rule).map(|p| p.title.clone()).collect::<Vec<_>>();
    println!("実際: M4={:?} M1={:?}", of("M4"), of("M1"));
    assert_eq!((of("M4").len(), of("M1").len()), (1, 0));
    assert!(of("M4")[0].contains("3 件"));
    has_all(MIGRATE, &repo_file(MIGRATE), &[NO_REASON]);
    has_all("「理由の書き方」", &section("理由の書き方"), &["該当する規則の ID を 1 つの一覧にして添えます"]);
    has_all("「終わりに伝えること」", &section("終わりに伝えること"), &["理由の記録が見つからなかった規則の数と ID"]);
}

// ---- REQ-0026-08-SUSPECT

#[test]
fn ac_0026_13_observation() {
    let shown = status(&Confirming::new(&full_project()).0).stdout;
    has_all("sdh status", &shown, &["OBS-0001", "問い合わせ"]);
    assert!(commands().iter().any(|c| c.starts_with("sdh new observation")));
    has_all("「終わりに伝えること」", &section("終わりに伝えること"), &["観測記録", "法則に合わない所"]);
}

#[test]
fn ac_0026_21_urgent() {
    let words = ["移行を停止して 1 件ずつ聞くことはしません", "個人情報の漏れやデータの破損", "移行を停止して、すぐ人に伝えます"];
    has_all("「不具合に見えるとき」", &section("不具合に見えるとき"), &words);
}

// ---- REQ-0026-09-LIVE

/// full_project に、受入基準のテストを加えた案件。
fn tested() -> SpecProject {
    full_project().with("go.mod", "module m\n\ngo 1.22\n").with("src/main/domain/a_test.go", &go_tests("domain", &["0001_01"]))
}

/// コンテキストと機能仕様に status: live を書く。
fn mark_live(c: &Confirming) {
    c.replace(MAP, "  - name: main\n", "  - name: main\n    status: live\n");
    c.replace(FEATURE, "title: t\n", "title: t\nstatus: live\n");
}

#[test]
fn ac_0026_14_mark() {
    let c = Confirming::new(&tested());
    c.confirmed(&STAGES[..4]);
    c.0.commit_all("確認の記録");
    mark_live(&c);
    let report = judged_against(c.0.path(), "HEAD", false);
    println!("実際: エラー={} SPEC-LIVE-CHANGE={:?}", errors(&report), messages(&report, "SPEC-LIVE-CHANGE"));
    assert_eq!((errors(&report), messages(&report, "SPEC-LIVE-CHANGE").len()), (0, 0));
    let states = ["field", "strategy", "model", "feature"].map(|name| c.state(name).status);
    assert_eq!(states, [SignoffStatus::Valid, SignoffStatus::Stale, SignoffStatus::Stale, SignoffStatus::Stale]);
}

#[test]
fn ac_0026_15_guard() {
    let c = Confirming::new(&tested());
    mark_live(&c);
    c.0.commit_all("稼働中");
    c.replace(FEATURE, "then: t }", "then: 変えた結果 }");
    let count = || of_law(&judged_against(c.0.path(), "HEAD", false), "SPEC-LIVE-CHANGE").iter().map(|f| f.severity).collect::<Vec<_>>();
    let first = count();
    c.0.write("spec/changes/CHG-0001.yaml", real_ids(&change("CHG-0001", "AC@0001-01", "")));
    let second = count();
    println!("実際: SPEC-LIVE-CHANGE={first:?} 変更要求の後={second:?}");
    assert_eq!((first, second), (vec![Severity::Error], vec![]));
}

// ---- REQ-0026-10-RESUME

#[test]
fn ac_0026_16_done() {
    let c = Confirming::new(&full_project());
    c.confirmed(&["field"]);
    has_all("field だけの sdh status", &status(&c.0).stdout, &["次にすること：strategy の審査"]);
    let c = Confirming::new(&full_project());
    c.confirmed(&STAGES);
    has_all("すべて確認した sdh status", &status(&c.0).stdout, &["すべての工程が確認済みです"]);
    has_all(MIGRATE, &repo_file(MIGRATE), &["すべての工程が確認済みです", "次にすること", "/sdh:sdh-run"]);
}

#[test]
fn ac_0026_17_record() {
    const STORY: &str = "spec/stories/STORY-0001.yaml";
    let w = Workspace::empty();
    w.write(STORY, "format: sdh/story@1\nid: STORY-0001\ntitle: 移行\nas: 保守する人\nwant: 移したい\nso_that: 壊さずに変えるため\n");
    w.init_git("dev@example.com").commit_all("ストーリー");
    let blob = w.git(&["hash-object", STORY]);
    w.write(RECORD, format!("---\nformat: sdh/detail@1\nderives_from:\n  - {{ id: STORY-0001, blob: {} }}\n---\n# 移行の記録\n", blob.trim()));
    has_all("sdh status", &status(&w).stdout, &["次にすること：field の審査"]);
    let (_, json) = checked(w.path());
    let laws: Vec<String> = listed(&json, "findings").iter().filter_map(|f| f.get("law")?.as_str().map(String::from)).collect();
    println!("実際: 指摘の法則={laws:?}");
    assert!(!laws.iter().any(|l| l.starts_with("DETAIL-")));
    has_all("「移行の記録」", &section("移行の記録"), &[RECORD, "終えた手順", "移行は終わった"]);
}

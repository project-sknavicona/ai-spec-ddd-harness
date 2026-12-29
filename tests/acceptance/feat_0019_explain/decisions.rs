//! 要判断事項の一覧と、作り直しても同じ HTML になること。

use sdh::confirmation::domain::resolution::{Resolution, ResolutionRecords};
use sdh::showcase::domain::figure_speech::figure_speech;
use sdh::showcase::presentation::explain::id_tips::with_id_tips;
use sdh::verdict::domain::confirmed::{SignoffKind, SignoffStatus};

use super::running::Server;
use super::pages::{Viewed, check_titles, has, part_of, text, titles};
use crate::support::confirming::{APPROVER, AUTHOR, Confirming, FEATURE, bundle, change, full_project, undecided_field};
use crate::support::spec_project::SpecProject;

/// field の審査が有効で、要判断事項が 2 件ある案件。strategy は未審査で 3 件ある。
fn field_examined() -> Confirming {
    let named = "contexts:\n  - name: main\nname: 貸出の管理\npurpose: 延滞を減らす\nbackground: 台帳では漏れる\n";
    let c = Confirming::new(&undecided_field().replacing("spec/strategic/context-map.yaml", "contexts:\n  - name: main\n", named));
    c.signed(SignoffKind::Examination, "field", APPROVER, "2026-02-03T04:05:06Z");
    c
}

#[test]
fn ac_0019_12_same_html_is_made_again() {
    let c = field_examined();
    let pages = || {
        let v = Viewed::new(&c);
        [v.overview("model"), v.full_text("model"), v.all_decisions()]
    };
    let (first, second) = (pages(), pages());
    for ((name, first), second) in ["/s/model", "/d/model/*", "/j/"].iter().zip(&first).zip(&second) {
        println!("実際: {name} 1 回目と 2 回目が同じ={} 長さ={}", first == second, first.len());
        assert!(!first.is_empty());
        assert_eq!(first, second, "{name}");
    }
}

#[test]
fn ac_0019_13_settled_stage_shows_no_questions() {
    let c = field_examined();
    let (field, strategy) = (c.points("field"), c.points("strategy"));
    assert_eq!((field.len(), strategy.len()), (2, 3), "前提の件数");
    let page = Viewed::new(&c).all_decisions();
    let shown = titles(part_of(&page, "strategy"));
    println!("実際: strategy の問い={shown:#?}");
    assert_eq!(shown, strategy.iter().map(|p| plain(&p.title)).collect::<Vec<_>>());
    let settled = text(part_of(&page, "field"));
    println!("実際: field の部分={settled}");
    assert!(titles(part_of(&page, "field")).is_empty());
    assert!(field.iter().all(|p| !text(&page).contains(&plain(&p.title))), "field の問いが出ている");
    for want in ["この工程は審査が済んでいます", "2026-02-03", APPROVER, "spec/examinations/field.yaml"] {
        assert!(has(&settled, want));
    }
    assert!(has(&text(&page), "審査・承認が済んだ工程の 2 件は除いています"));
}

#[test]
fn ac_0019_14_past_answers_are_shown() {
    let c = Confirming::new(&full_project());
    let points = c.points("strategy");
    let (asked, other) = (&points[0], &points[1]);
    assert_ne!(asked.key, other.key, "前提の鍵");
    c.signed(SignoffKind::Examination, "strategy", APPROVER, "2026-01-01T00:00:00Z");
    let fixed = |note: &str, day: u32| Resolution::fixed(&asked.key, &asked.title, note, APPROVER, &format!("2026-01-0{day}T00:00:00Z"));
    let mut records = ResolutionRecords::empty(&bundle("strategy"));
    let last = Resolution::accepted(&asked.key, &asked.title, "規模が小さい", APPROVER, "2026-01-05T00:00:00Z", "examine");
    records.add(&bundle("strategy"), vec![fixed("いちばん古い対処", 2), fixed("", 3), fixed("名前を直した", 4), last]);
    c.files().save_resolutions(&bundle("strategy"), &records).unwrap();
    c.replace("spec/strategic/context-map.yaml", "  - name: main\n", "  - name: main\n    title: 貸出\n");
    assert_eq!(c.state("strategy").status, SignoffStatus::Stale, "前提の状態");

    let page = Viewed::new(&c).all_decisions();
    let cards: Vec<String> = part_of(&page, "strategy").split("class=\"qcard").skip(1).map(text).collect();
    println!("実際: 項目={cards:#?}");
    let with_past: Vec<&String> = cards.iter().filter(|card| card.contains("前にも出た項目です。前の対処")).collect();
    assert_eq!(with_past.len(), 1, "前の対処が出る項目の数");
    let card = with_past[0];
    assert!(card.contains(&plain(&asked.title)));
    let at = |part: &str| card.find(part).unwrap_or_else(|| panic!("「{part}」が無い"));
    let order = [at("前にも出た項目です。前の対処"), at("そのまま認めた"), at("：規模が小さい"), at("：名前を直した"), at("（理由の記録なし）")];
    println!("実際: 出る位置={order:?}");
    assert!(order.is_sorted());
    assert!(has(card, "ほかに 1 件（spec/resolutions/strategy.yaml）"));
    assert!(!has(card, "いちばん古い対処"));
}

#[test]
fn ac_0019_15_same_questions_as_command() {
    let c = Confirming::new(&undecided_field());
    let shown = c.run(AUTHOR, &["examine", "field"], "n\n").stdout;
    let numbered = |line: &str| line.split_once(". ").filter(|(number, _)| number.parse::<usize>().is_ok()).map(|(_, title)| title.replace('`', ""));
    let command: Vec<String> = shown.lines().filter_map(numbered).collect();
    let v = Viewed::new(&c);
    let (all, checks) = (titles(part_of(&v.all_decisions(), "field")), check_titles(&v.checks("field")));
    println!("実際: /j/={all:#?} /c/field={checks:#?} sdh examine field={command:#?}");
    assert_eq!(all.len(), 2);
    assert_eq!(all, checks);
    assert_eq!(all, command);
}

#[test]
fn ac_0019_50_checks_page_ignores_state() {
    let c = field_examined();
    let v = Viewed::new(&c);
    let (checks, all) = (check_titles(&v.checks("field")), titles(part_of(&v.all_decisions(), "field")));
    println!("実際: /c/field の問い={checks:#?} /j/ の field の問い={all:?}");
    assert_eq!(checks, c.points("field").iter().map(|p| plain(&p.title)).collect::<Vec<_>>());
    assert_eq!((checks.len(), all.len()), (2, 0));
}

#[test]
fn ac_0019_30_ids_have_tips() {
    let project = full_project().replacing(FEATURE, "ears: e\n", "ears: 督促の対象を出す\n");
    let project: SpecProject = project.with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "REQ-0001-01", ""));
    let v = Viewed::new(&Confirming::new(&project));
    let page = "<html><head><title>REQ-0001-01</title><style>/* REQ-0001-01 */</style></head><body><p title=\"REQ-0001-01\">見る：REQ-0001-01。</p><script>'REQ-0001-01'</script></body></html>";
    let tipped = with_id_tips(v.given(), page);
    println!("実際: 付けた後={tipped}");
    let (before, rest) = tipped.split_once("見る：").unwrap();
    assert_eq!(before, page.split_once("見る：").unwrap().0, "title・style・属性の値");
    let (tip, after) = rest.split_once("REQ-0001-01</span>").unwrap();
    assert!(tip.contains("督促の対象を出す"), "説明={tip}");
    assert_eq!(after, "。</p><script>'REQ-0001-01'</script></body></html>");
    // 本物のページ：変更要求の本文に書いてある要求の ID
    let change = with_id_tips(v.given(), &v.change("CHG-0001"));
    assert!(change.contains(tip), "変更要求のページに説明が付いていない");
}

/// 問いの文から、コードの印を除いたもの。
fn plain(title: &str) -> String {
    title.replace('`', "")
}

#[test]
fn ac_0019_66_time_numbers_have_tips() {
    let model = "format: sdh/model@1\ncontext: ordering\naggregates:\n  - name: Order\n    root: Order\n    invariants:\n      - { id: INV-0X54G1A8-KEEP, statement: 合計は明細の和である, rationale: r }\npolicies:\n  - { id: POL-0X54G1A8, name: Rule, statement: s, rationale: INV-0X54G1A8-KEEP と ADR-0X54G1A8-ONE-WAY のとおり }\n";
    let project = SpecProject::new()
        .with("spec/field.yaml", "format: sdh/field@1\ncontexts: [ordering]\nlaws: [builtin/*]\n")
        .with("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - name: ordering\n")
        .with("spec/contexts/ordering/model.yaml", model)
        .with("spec/decisions/ADR-0X54G1A8-ONE-WAY.md", "---\nformat: sdh/decision@1\nid: ADR-0X54G1A8-ONE-WAY\ntitle: 一方向にする\n---\n");
    let c = Confirming::new(&project);
    let server = Server::start(&c.0);
    let page = server.page("/d/model/*");
    let reason = page.split("のとおり").find(|part| part.contains("INV-0X54G1A8-KEEP") && part.contains("ADR-0X54G1A8-ONE-WAY")).unwrap();
    let inv = "data-tip=\"不変条件（ordering・Order）：合計は明細の和である\">INV-0X54G1A8-KEEP</span> と ";
    let adr = "data-tip=\"設計判断の記録：一方向にする\">ADR-0X54G1A8-ONE-WAY</span>";
    let (_, shown) = reason.split_once(inv).expect("不変条件の説明が、理由の文の ID に付いていない");
    println!("実際: 理由の文={inv}{shown}");
    assert!(shown.contains(adr), "設計判断の説明が付いていない");
}

#[test]
fn ac_0019_67_time_numbers_are_not_read_aloud() {
    let speech = figure_speech(&[], "注文は INV-0X54G1A8-KEEP と AC@0X54G1A8-01 を守る".replace('@', "-").as_str()).unwrap();
    println!("実際: {}", speech.say);
    assert!(["INV", "AC", "0X54G1A8", "KEEP", "01"].iter().all(|word| !speech.say.contains(word)));
    assert!(speech.say.contains("注文は") && speech.say.contains("守る"));
}

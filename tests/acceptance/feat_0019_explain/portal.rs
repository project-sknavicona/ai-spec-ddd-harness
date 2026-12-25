//! 入口のページ：要望（/st/）とデモ（/demo/）。テストの結果の出し方と、読む人に向けた言葉。

use sdh::attestation::domain::acceptance_id::AcceptanceId;
use sdh::attestation::domain::outcome::AcceptanceResult;
use sdh::attestation::domain::receipt::Receipt;
use sdh::attestation::infrastructure::receipt_files;
use sdh::foundation::infrastructure::git;
use sdh::showcase::domain::voice_engine::VoiceEnvironment;
use sdh::showcase::presentation::demo::demo;

use super::pages::{has, text};
use super::running::*;
use crate::support::confirming::{Confirming, change};
use crate::support::spec_project::{SpecProject, real_ids};
use crate::support::strings;

const OLD: &str = "その後に変えた内容では、まだ確認していません";
const UNCOMMITTED: &str = "保存（コミット）していない変更がある状態で確認した結果なので、今の内容の結果とは限りません";
const STORY_PAGE: &str = "/st/STORY-0001";

/// 受領証を残す。results は、受入基準の番号と結果。
fn receipt(c: &Confirming, commit: &str, at: &str, results: &[(&str, &str)], dirty: bool) {
    let results = results.iter().map(|(id, name)| (AcceptanceId::new(&real_ids(&format!("AC@{id}"))), AcceptanceResult::from_name(name))).collect();
    receipt_files::save(c.0.path(), &Receipt { commit: commit.into(), at: at.into(), dirty, results, ..Receipt::default() }).unwrap();
}

/// STORY-0001 に応える機能を 1 つ持つ案件。受入基準は count 件で、番号は 0001-01 から。
fn with_acceptances(count: usize) -> SpecProject {
    let row = |n: usize| format!("  - {{ id: AC@0001-{n:02}, requirement: REQ-0001-01, given: g, when: w, then: t }}\n");
    let rows: String = (1..=count).map(row).collect();
    let acceptance = if count == 0 { String::new() } else { format!("acceptance:\n{rows}") };
    whole_project().with(
        "spec/features/FEAT-0001.yaml",
        &format!("format: sdh/feature@1\nid: FEAT-0001\ntitle: 朝の一覧\nstories: [STORY-0001]\nrequirements:\n  - {{ id: REQ-0001-01, ears: e, rationale: r }}\n{acceptance}"),
    )
}

/// 結果の名前のうち、文の先頭にあるもの。
fn result_at_start(text: &str) -> String {
    let known = ["通過", "失敗", "不合格", "合格", "未実行", "飛ばした", "結果なし"];
    known.iter().find(|name| text.trim_start().starts_with(**name)).map_or("", |name| name).to_string()
}

/// 要望のページの、受入基準の ID の後ろにある結果。番号の順。
fn story_results(page: &str, count: usize) -> Vec<String> {
    let page = text(page);
    let after = |n| page.split_once(&real_ids(&format!("AC@0001-{n:02} "))).map_or("", |(_, rest)| rest);
    let shown = (1..=count).map(|n| result_at_start(after(n))).collect();
    println!("実際: 要望のページの結果={shown:?}");
    shown
}

/// 実装と検証の全文の、受入基準の行の最後の欄にある結果。番号の順。
fn verify_results(page: &str, count: usize) -> Vec<String> {
    let row = |n| page.split_once(&real_ids(&format!("<tr id=\"ac-AC@0001-{n:02}\""))).and_then(|(_, rest)| rest.split("</tr>").next());
    let last = |row: &str| text(row.rsplit("<td").next().unwrap().split_once('>').unwrap().1);
    let shown = (1..=count).map(|n| result_at_start(&row(n).map(last).unwrap_or_default())).collect();
    println!("実際: 全文の結果={shown:?}");
    shown
}

#[test]
fn ac_0019_16_results_of_this_commit() {
    let c = Confirming::new(&with_acceptances(5));
    let results = [("0001-01", "pass"), ("0001-02", "fail"), ("0001-03", "not_run"), ("0001-04", "skip")];
    receipt(&c, &git::head(c.0.path()), "2026-12-22T10:00:00Z", &results, false);
    let server = Server::start(&c.0);
    let (story, verify) = (server.page(STORY_PAGE), server.page("/d/verify/*"));
    assert_eq!(story_results(&story, 5), ["通過", "失敗", "未実行", "未実行", "結果なし"]);
    assert_eq!(verify_results(&verify, 5), ["合格", "不合格", "未実行", "飛ばした", "結果なし"]);
    for page in [story, verify] {
        for note in [OLD, UNCOMMITTED, "今のコミットでは、まだテストの記録", "コミットしていない変更がある状態"] {
            assert!(!has(&page, note));
        }
    }
}

#[test]
fn ac_0019_17_results_with_uncommitted_changes() {
    let c = whole();
    receipt(&c, &git::head(c.0.path()), "2026-12-22T10:00:00Z", &[("0001-01-LIST", "pass")], true);
    let page = Server::start(&c.0).page(STORY_PAGE);
    assert!(has(&page, "テスト 1 件すべて合格") && has(&page, UNCOMMITTED));
}

#[test]
fn ac_0019_18_newer_of_old_receipts() {
    let c = whole();
    receipt(&c, &"a".repeat(40), "2026-12-20T10:00:00Z", &[("0001-01-LIST", "fail")], false);
    receipt(&c, "0123456789abcdef0123456789abcdef01234567", "2026-12-21T10:00:00Z", &[("0001-01-LIST", "pass")], false);
    let page = Server::start(&c.0).page(STORY_PAGE);
    assert!(has(&page, "テスト 1 件すべて合格") && has(&page, "コミット 0123456789）") && has(&page, OLD));
    assert!(!has(&page, "0123456789a"));
}

#[test]
fn ac_0019_19_no_receipt() {
    let c = Confirming::new(&with_acceptances(1));
    let server = Server::start(&c.0);
    let (story, verify) = (server.page(STORY_PAGE), server.page("/d/verify/*"));
    assert_eq!([story_results(&story, 1), verify_results(&verify, 1)], [["結果なし"], ["結果なし"]]);
    assert!(has(&text(&story), "受入基準 0 / 1 通過"));
    assert!(has(&story, "テストの受領証がまだありません"));
}

#[test]
fn ac_0019_24_tally_of_each_story() {
    let story = "format: sdh/story@1\nid: STORY-0002\ntitle: 予約\nas: 司書\nwant: 予約を受けたい\nso_that: 待たせないため\n";
    let project = with_acceptances(16).with("spec/stories/STORY-0002.yaml", story).feature("FEAT-0009", "").replacing("spec/features/FEAT-0009.yaml", "title: t", "title: 棚卸し");
    let c = Confirming::new(&project);
    let ids: Vec<String> = (1..=14).map(|n| format!("0001-{n:02}")).collect();
    let results: Vec<(&str, &str)> = ids.iter().enumerate().map(|(i, id)| (id.as_str(), if i < 13 { "pass" } else { "fail" })).collect();
    receipt(&c, &git::head(c.0.path()), "2026-12-22T10:00:00Z", &results, false);
    let server = Server::start(&c.0);
    let page = server.page("/st/");
    assert!(has(&page, "テスト 16 件のうち 13 件が合格（不合格 1 件・まだ確認していない 2 件）"));
    let loose = page.split_once("どの要望にも対応していない機能").unwrap().1;
    assert!(has(loose, "棚卸し"));
    assert!(!has(&page, "FEAT-0009"));
    assert!(has(&server.page("/st/STORY-0002"), "まだ作っていません"));
}

/// 折りたたみ「開発者向けの詳しい情報」の、外と中。
fn around_details(page: &str) -> (String, String) {
    let (before, rest) = page.split_once("<details class=\"dev\">").unwrap();
    let mut depth = 1;
    let ends = regex::Regex::new("<(/?)details").unwrap();
    let end = ends.captures_iter(rest).find_map(|found| {
        depth += if found[1].is_empty() { 1 } else { -1 };
        (depth == 0).then(|| found.get(0).unwrap().start())
    });
    let (inside, after) = rest.split_at(end.unwrap());
    (format!("{before}{after}"), inside.to_string())
}

#[test]
fn ac_0019_25_words_for_first_readers() {
    let c = whole();
    receipt(&c, &git::head(c.0.path()), "2026-12-22T10:00:00Z", &[("0001-01-LIST", "pass")], false);
    c.0.write("demo/product.yaml", script("kind: product\n", ""));
    build_demos(&c);
    let server = Server::start(&c.0);
    let (outside, inside) = around_details(&server.page(STORY_PAGE));
    let words = [
        "誰として", "何をしたい・", "なぜなら", "ストーリー", "受入基準", "機能仕様", "業務の区切り", "受領証", "要判断事項の一覧", "FEAT-", concat!("AC-", "0001"), "sdh",
        "出来上がったもの", "道具", "依頼",
    ];
    for page in [server.page("/"), server.page("/st/"), server.page("/demo/"), outside] {
        let templates = regex::Regex::new(r"(?s)<template.*?</template>").unwrap();
        let page = templates.replace_all(&page, "");
        // text() は title を除くので、別に足す
        let title = page.split_once("<title>").and_then(|(_, rest)| rest.split_once("</title>")).expect("title が無い").0;
        let shown = format!("{title}\n{}", text(&page));
        println!("実際: title={title} 文字={shown}");
        for word in words {
            assert!(!shown.contains(word), "{word}");
        }
    }
    assert!(has(&inside, "FEAT-0001") && has(&inside, concat!("AC-", "0001-01")));
}

fn script(head: &str, voice: &str) -> String {
    format!("format: sdh/demo@1\n{head}title: 朝の一覧\nsummary: 期限切れが並びます。\n{voice}scenes:\n  - title: 一覧\n    narration: 朝、開きます。\n")
}

/// 音声を使わずに、すべての台本の HTML を作る。
fn build_demos(c: &Confirming) {
    let nothing = VoiceEnvironment { url: String::new(), command_path: Some("".into()), data_dir: None, in_container: false };
    let (mut stdout, mut stderr) = (vec![], vec![]);
    let code = demo(&strings(&["--root", c.0.path().to_str().unwrap(), "--no-voice"]), &nothing, &mut stdout, &mut stderr);
    assert_eq!(code, 0, "{}{}", String::from_utf8_lossy(&stdout), String::from_utf8_lossy(&stderr));
}

/// ストーリーが 2 つあり、CHG-0001 は STORY-0001 から書いて、STORY-0002 に応える要求を変える案件。
fn two_stories() -> Confirming {
    let story = |id: &str, title: &str| format!("format: sdh/story@1\nid: {id}\ntitle: {title}\nas: 司書\nwant: w\nso_that: s\n");
    let feature = whole_project().feature("FEAT-0002", "stories: [STORY-0002]\n");
    Confirming::new(
        &feature
            .with("spec/stories/STORY-0001.yaml", &story("STORY-0001", "延滞の要望"))
            .with("spec/stories/STORY-0002.yaml", &story("STORY-0002", "予約の要望"))
            .with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "REQ-0002-01", "story: STORY-0001\n")),
    )
}

#[test]
fn ac_0019_26_demos_in_order() {
    let c = two_stories();
    c.0.write("demo/product.yaml", script("kind: product\n", ""))
        .write("demo/story-STORY-0001.yaml", script("kind: story\nstory: STORY-0001\n", ""))
        .write("demo/story-STORY-0001-initial.yaml", script("kind: story\nstory: STORY-0001\nedition: initial\n", ""))
        .write("demo/change-CHG-0001.yaml", script("kind: change\nchange: CHG-0001\n", ""));
    build_demos(&c);
    c.0.write("demo/story-STORY-0002.yaml", script("kind: story\nstory: STORY-0002\n", ""));
    let page = Server::start(&c.0).page("/demo/");
    let keys: Vec<String> = regex::Regex::new(r#"<button[^>]*data-key="([^"]*)""#).unwrap().captures_iter(&page).map(|found| found[1].to_string()).collect();
    println!("実際: デモの並び={keys:?}");
    assert_eq!(keys, ["product", "story-STORY-0001", "change-CHG-0001", "story-STORY-0001-initial", "story-STORY-0002", "change-CHG-0001"]);
    let second = page.split_once("data-key=\"story-STORY-0002\"").unwrap().1;
    let button = second.split("</button>").next().unwrap();
    println!("実際: STORY-0002 のボタン={button}");
    assert!(button.starts_with(" disabled") && button.contains("まだ作られていません"));
}

#[test]
fn ac_0019_27_credits_of_all_demos() {
    let c = two_stories();
    let voice = |speaker: u32, name: &str| format!("voice: {{ speaker: \"{speaker}\", credit: \"VOICEVOX:{name}\" }}\n");
    c.0.write("demo/product.yaml", script("kind: product\n", &voice(3, "ずんだもん")));
    build_demos(&c);
    c.0.write("demo/story-STORY-0001.yaml", script("kind: story\nstory: STORY-0001\n", &voice(2, "四国めたん")));
    let page = Server::start(&c.0).page("/demo/");
    assert!(has(&page, "VOICEVOX:ずんだもん") && has(&page, "VOICEVOX:四国めたん"));
}

#[test]
fn ac_0019_28_no_stories_and_no_demos() {
    let c = Confirming::new(&SpecProject::new());
    let server = Server::start(&c.0);
    assert!(has(&server.page("/st/"), "要望はまだありません"));
    assert!(has(&server.page("/demo/"), "デモはまだありません"));
}

#[test]
fn ac_0019_51_commits_that_only_add_records() {
    let page_after = |records: usize, code: bool| {
        let c = whole();
        receipt(&c, &git::head(c.0.path()), "2026-12-22T10:00:00Z", &[("0001-01-LIST", "pass")], false);
        for n in 0..records {
            c.0.write("spec/approvals/note.yaml", format!("n: {n}\n"));
            c.0.git(&["add", "spec/approvals"]);
            c.0.git(&["commit", "-q", "-m", "記録"]);
        }
        if code {
            c.0.write("src/main/a.go", "package main\n");
            c.0.git(&["add", "src"]);
            c.0.git(&["commit", "-q", "-m", "コード"]);
        }
        let page = Server::start(&c.0).page(STORY_PAGE);
        println!("実際: 記録のコミット={records}、コードのコミット={code}");
        assert!(has(&page, "テスト 1 件すべて合格"));
        has(&page, OLD)
    };
    assert_eq!([page_after(19, false), page_after(20, false), page_after(0, true)], [false, true, true]);
}

#[test]
fn ac_0019_59_demos_that_cannot_play() {
    let c = two_stories();
    let server = Server::start(&c.0);
    c.0.write("demo/story-STORY-0001.yaml", "scenes: [\n");
    assert!(has(&server.page("/demo/"), "台本に誤りがあり、再生できません"));
    c.0.remove("demo/story-STORY-0001.yaml");
    c.0.write("demo/product.yaml", script("kind: product\n", ""));
    let page = server.page("/demo/");
    assert!(has(&page, "紹介のスライドは、まだありません。"));
    assert!(has(&page, "まだ作られていません") && !has(&page, "<iframe"));
}

#[test]
fn ac_0019_60_forms_of_tally() {
    let cases: [(usize, &[(&str, &str)], &str); 5] = [
        (0, &[], "テストはまだありません"),
        (2, &[], "テスト 2 件（まだ合格していません）"),
        (2, &[("0001-01", "pass"), ("0001-02", "pass")], "テスト 2 件すべて合格"),
        (3, &[("0001-01", "pass"), ("0001-02", "pass")], "テスト 3 件のうち 2 件が合格（まだ確認していない 1 件）"),
        (3, &[("0001-01", "pass"), ("0001-02", "pass"), ("0001-03", "fail")], "テスト 3 件のうち 2 件が合格（不合格 1 件）"),
    ];
    for (count, results, wanted) in cases {
        let c = Confirming::new(&with_acceptances(count));
        receipt(&c, &git::head(c.0.path()), "2026-12-22T10:00:00Z", results, false);
        assert!(has(&Server::start(&c.0).page("/st/"), wanted));
    }
}

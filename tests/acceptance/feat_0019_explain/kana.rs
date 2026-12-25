//! sdh explain --kana：図の読み上げの読みを出す。

use super::pages::text;
use super::running::*;
use super::voicevox::{Behavior, FakeVoicevox};
use crate::support::confirming::Confirming;

/// 図に「督促状」が出る案件。
fn project() -> Confirming {
    let c = Confirming::new(&whole_project().with("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: main, title: 督促状の係, purpose: 督促状を送る }\n"));
    c.0.write(".sdh/explain/readings.yaml", "督促: とくそく\n督促状: とくそくじょう\n");
    c
}

#[test]
fn ac_0019_44_readings_are_used() {
    let c = project();
    let voicevox = FakeVoicevox::start(Behavior::default());
    let out = explain(&c.0, &["--kana", "--url", &voicevox.url()]);
    let texts = voicevox.texts();
    assert!(texts.iter().any(|text| text.contains("とくそくじょう")));
    assert!(texts.iter().all(|text| !text.contains("督促") && !text.contains("とくそく状")));
    // 文の行と、タブで始まる読みの行が、組で出る
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(lines.len(), texts.len() * 2);
    for (pair, text) in lines.chunks(2).zip(&texts) {
        assert_eq!(pair[0], text);
        assert!(pair[1].starts_with('\t'));
    }
    assert_eq!(out.code, 0);

    // 出る文は、設計資料のページの図の文で、要望のページと変更要求のページだけにある文は出ない
    let server = Server::start(&c.0);
    let spoken = |pages: &[&str]| pages.iter().flat_map(|page| said(&server.page(page))).collect::<Vec<_>>();
    let design = spoken(&["/m/", "/spec/", "/s/field", "/s/strategy", "/s/model", "/s/feature", "/s/verify", "/d/field/*", "/d/strategy/*", "/d/model/*", "/d/feature/*", "/d/verify/*"]);
    let missing: Vec<&String> = texts.iter().filter(|text| !design.contains(text)).collect();
    println!("実際: 設計資料に無い文={missing:?}");
    assert!(missing.is_empty());
    let unread: Vec<&String> = design.iter().filter(|text| !texts.contains(text)).collect();
    println!("実際: 設計資料の図の文={} 件、そのうち出なかった文={unread:?}", design.len());
    assert!(!design.is_empty() && unread.is_empty());
    let others: Vec<String> = spoken(&["/st/", "/b/change:CHG-0001"]).into_iter().filter(|text| !design.contains(text)).collect();
    println!("実際: 要望と変更要求のページだけの文={} 件", others.len());
    assert!(!others.is_empty() && others.iter().all(|text| !texts.contains(text)));
}

/// ページの図の、読み上げる文。
fn said(page: &str) -> Vec<String> {
    let forms = [r#"data-say=\\?"([^"\\]*)\\?""#, r#""a":"/audio/[0-9a-f]+\.wav","s":"([^"]*)""#];
    forms.iter().flat_map(|form| regex::Regex::new(form).unwrap().captures_iter(page).map(|found| text(&found[1])).collect::<Vec<_>>()).collect()
}

#[test]
fn ac_0019_45_arguments() {
    let c = project();
    let voicevox = FakeVoicevox::start(Behavior::default());
    let url = voicevox.url();
    let code = |args: &[&str]| explain(&c.0, args).code;
    assert_eq!([code(&["--kana", "figures", "--url", &url]), code(&["--kana", "field", "--url", &url]), code(&["--kana", "--url", NO_VOICEVOX])], [0, 2, 2]);
}

#[test]
fn ac_0019_46_other_readings_are_shown() {
    let c = project();
    let voicevox = FakeVoicevox::start(Behavior::default());
    explain(&c.0, &["--kana", "--url", &voicevox.url()]);
    let texts = voicevox.texts();
    let refusing = FakeVoicevox::start(Behavior { refused: texts[1].clone(), ..Behavior::default() });
    let out = explain(&c.0, &["--kana", "--url", &refusing.url()]);
    let shown: Vec<&str> = out.stdout.lines().filter(|line| !line.starts_with('\t')).collect();
    let others: Vec<&String> = texts.iter().filter(|text| **text != texts[1]).collect();
    assert!(!others.is_empty());
    assert_eq!(shown, others);
    assert_eq!(out.code, 1);
}

//! 台本の場所・形・声。

use super::project::*;

#[test]
fn ac_0020_01_place() {
    let places = [
        ("kind: product\n", PRODUCT),
        ("kind: story\nstory: STORY-0001\n", STORY),
        ("kind: story\nstory: STORY-0001\nedition: initial\n", INITIAL),
        ("kind: change\nchange: CHG-0001\n", "demo/change-CHG-0001.yaml"),
        ("kind: full\n", "demo/full.yaml"),
    ];
    for (head, path) in places {
        accepted(path, &script(head, SCENE));
        refused("demo/x.yaml", &script(head, SCENE));
    }
}

#[test]
fn ac_0020_02_required() {
    let change = "kind: change\nchange: CHG-0001\n";
    let changes = "demo/change-CHG-0001.yaml";
    refused(PRODUCT, &product(SCENE).replace("demo@1", "demo@9"));
    refused(PRODUCT, &product(SCENE).replace("title: 貸出\n", ""));
    refused(PRODUCT, &product("scenes: []\n"));
    refused(STORY, &script("kind: story\n", SCENE));
    refused(changes, &script(&format!("{change}edition: initial\n"), SCENE));
    refused(PRODUCT, &product(&format!("date: 2026-13-01\n{SCENE}")));
    refused(PRODUCT, &product(&format!("date: 2026/12/22\n{SCENE}")));

    let w = project();
    w.remove("spec/changes/CHG-0001.yaml");
    w.write(changes, script(change, SCENE));
    let out = run(&w, &["--no-voice", changes]);
    assert!(out.code == 1 && out.stdout.contains("[エラー]") && out.stdout.contains("変更要求 CHG-0001 はありません"));
    assert!(!has(&w, &html(changes)));
}

#[test]
fn ac_0020_03_screen() {
    let screens = [
        "kind: html, body: \"<script >x</script>\"",
        "kind: html, body: \"\"",
        "kind: image, src: \"https://example.invalid/a.png\"",
        "kind: image, src: /etc/a.png",
        "kind: image, src: ../a.png",
        "kind: image, src: assets/none.png",
        "kind: video, body: x",
    ];
    for screen in screens {
        refused(PRODUCT, &product(&format!("{SCENE}    screen: {{ {screen} }}\n")));
    }
}

#[test]
fn ac_0020_04_none() {
    let out = run(&project(), &["--no-voice"]);
    assert!(out.code == 0 && out.stdout.contains("デモの台本はまだありません"));
}

#[test]
fn ac_0020_05_continue() {
    let w = project();
    w.write(PRODUCT, product("scenes: []\n")).write(STORY, story(SCENE));
    let out = run(&w, &["--no-voice"]);
    let made = has(&w, "demo/story-STORY-0001.html");
    println!("実際: story の HTML があるか={made}");
    assert!(out.code == 1 && made && out.stdout.contains(&format!("[エラー] {PRODUCT}：")));
}

#[test]
fn ac_0020_06_allowed() {
    for (speaker, credit) in [("14", "VOICEVOX:冥鳴ひまり"), ("3", "VOICEVOX:ずんだもん"), ("2", "VOICEVOX:四国めたん")] {
        let page = accepted(PRODUCT, &product(&format!("voice: {{ speaker: \"{speaker}\", credit: \"{credit}\" }}\n{SCENE}")));
        println!("実際: {credit} があるか={}", page.contains(credit));
        assert!(page.contains(&format!("音声：{credit}")));
    }
    assert!(accepted(PRODUCT, &product(SCENE)).contains("音声：VOICEVOX:四国めたん"));
    let w = project();
    w.write(PRODUCT, product(SCENE));
    let voice = sdh::showcase::domain::demo_source::load_script(&loaded(&w).files(), PRODUCT).unwrap().script.effective_voice();
    println!("実際: 既定の声={voice:?}");
    assert_eq!((voice.speaker.as_str(), voice.speed, voice.credit.as_str()), ("2", 1.0, "VOICEVOX:四国めたん"));
}

#[test]
fn ac_0020_07_denied() {
    let voice = "voice: { speaker: \"99\", credit: \"VOICEVOX:だれか\" }\n";
    assert!(refused(PRODUCT, &product(&format!("{voice}{SCENE}"))).contains("利用規約"));
}

#[test]
fn ac_0020_46_refuse_more() {
    refused(PRODUCT, &script("kind: movie\n", SCENE));
    refused("demo/story-STORY-0009.yaml", &script("kind: story\nstory: STORY-0009\n", SCENE));
    refused(PRODUCT, &product("scenes:\n  - narration: 一覧を開く。\n"));
    refused(PRODUCT, &product("scenes:\n  - title: 一覧\n"));
    refused(PRODUCT, &product(&format!("{SCENE}    seconds: -1\n")));
    refused(PRODUCT, &product(&format!("voice: {{ speaker: a, credit: \"VOICEVOX:四国めたん\" }}\n{SCENE}")));
    accepted(PRODUCT, &product(&format!("date: 2026-02-31\n{SCENE}")));
}

#[test]
fn ac_0020_47_credit_only() {
    let error = refused(PRODUCT, &product(&format!("voice: {{ credit: \"VOICEVOX:ずんだもん\" }}\n{SCENE}")));
    assert!(error.contains("speaker") && error.contains("数で"));
}

#[test]
fn ac_0020_56_speaker_only() {
    let error = refused(PRODUCT, &product(&format!("voice: {{ speaker: \"2\" }}\n{SCENE}")));
    assert!(error.contains("voice の credit は、利用規約を確認した声のどれかです"));
}

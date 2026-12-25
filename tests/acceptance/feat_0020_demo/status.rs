//! `sdh status` に出す、デモの直すべき点。ここでは表示する行の一覧を調べる。コマンドを通した確認は feat_0014_rework/status.rs にある。

use sdh::showcase::application::demo_problems::demo_problems;

use super::super::support::Workspace;
use super::super::support::spec_project::{feature, real_ids};
use super::project::*;

fn problems(w: &Workspace) -> Vec<String> {
    let found = demo_problems(&loaded(w));
    println!("実際: 直すべき点={found:#?}");
    found
}

#[test]
fn ac_0020_35_list_problems() {
    let has_line = |w: &Workspace, text: &str| assert!(problems(w).iter().any(|line| line.contains(text)), "{text}");

    let w = project();
    w.write("demo/full.yaml", script("kind: full\n", SCENE));
    run(&w, &["--no-voice"]);
    w.write("demo/full.yaml", script("kind: full\nsummary: 変えた\n", SCENE));
    has_line(&w, "demo/full.html が台本より古い");

    let w = project();
    w.write("spec/features/FEAT-0002.yaml", real_ids(&feature("FEAT-0002", "stories: [STORY-0002]\n")));
    w.write(PRODUCT, product(&format!("{CHAPTER}{SCENE}    story: STORY-0001\n")));
    has_line(&w, "STORY-0002 のスライドがありません");

    let w = project();
    let initial = script("kind: story\nstory: STORY-0001\nedition: initial\n", SCENE);
    w.write(INITIAL, &initial);
    w.init_git("a@example.com").commit_all("x");
    assert!(!problems(&w).iter().any(|line| line.contains("書き直しません")));
    w.write(INITIAL, format!("{initial}summary: 書き換えた\n"));
    has_line(&w, "初期版は書き直しません");

    let w = project();
    w.write(PRODUCT, product(SCENE));
    run(&w, &["--no-voice"]);
    has_line(&w, "demo/product.yaml の音声が 2 件ありません");
}

#[test]
fn ac_0020_54_old_kind() {
    let w = project();
    w.write("demo/full.yaml", script("kind: full\n", SCENE));
    let found = problems(&w);
    let moved = "demo/full.yaml：製品のデモの旧名です。kind: product にして demo/product.yaml へ移します";
    assert!(found.iter().any(|line| line.starts_with(moved)));
    assert!(found.iter().any(|line| line == "demo/full.html がありません（sdh demo demo/full.yaml で作る）"));
}

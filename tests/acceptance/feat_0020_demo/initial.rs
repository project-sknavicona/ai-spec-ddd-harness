//! ストーリーのデモの初期版。

use super::super::support::Workspace;
use super::project::*;

const WITH_IMAGE: &str = "scenes:\n  - title: 一覧\n    narration: 一覧を開く。\n    screen: { kind: image, src: assets/a.png }\n";

/// ストーリーの台本をコミットした案件。
fn committed(content: &str) -> Workspace {
    let w = project();
    w.write(STORY, content);
    w.init_git("a@example.com").commit_all("x");
    w
}

fn rewrite(w: &Workspace) {
    let content = w.read(STORY);
    w.write(STORY, format!("{content}summary: 書き換えた\n"));
}

#[test]
fn ac_0020_31_keep() {
    let w = project();
    let original = story(WITH_IMAGE);
    w.write(STORY, &original).write("demo/assets/a.png", "前の画像");
    w.init_git("a@example.com").commit_all("x");
    let date = w.git(&["log", "-1", "--format=%as"]);
    rewrite(&w);
    w.write("demo/assets/a.png", "新しい画像");
    let out = run(&w, &["--no-voice", STORY]);
    let kept = w.read(INITIAL);
    let image = w.read("demo/assets/initial/STORY-0001/a.png");
    println!("実際: 初期版={kept}\n実際: 初期版の画像={image}");
    let (comment, rest) = kept.split_once('\n').unwrap();
    assert!(comment.starts_with('#'), "{comment}");
    let body = original.replace("assets/a.png", "assets/initial/STORY-0001/a.png");
    assert_eq!(rest, format!("edition: initial\ndate: {date}\n{body}"));
    assert_eq!(image, "前の画像");
    assert!(has(&w, &html(INITIAL)) && out.code == 0);
}

#[test]
fn ac_0020_32_keep_once() {
    let w = committed(&story(SCENE));
    rewrite(&w);
    run(&w, &["--no-voice", STORY]);
    let kept = w.read(INITIAL);
    w.commit_all("y");
    w.write(STORY, story(&SCENE.replace("一覧を開く", "一覧を見る")));
    run(&w, &["--no-voice", STORY]);
    println!("実際: 初期版が同じか={}", w.read(INITIAL) == kept);
    assert_eq!(w.read(INITIAL), kept);
}

#[test]
fn ac_0020_33_not_keep() {
    let not_kept = |name: &str, w: &Workspace, args: &[&str]| {
        run(w, &[args, &["--no-voice", STORY]].concat());
        println!("実際: {name}：初期版があるか={}", has(w, INITIAL));
        assert!(!has(w, INITIAL), "{name}");
    };
    let w = committed(&story(SCENE));
    not_kept("HEAD と同じ", &w, &[]);
    w.write(STORY, story(SCENE).replace('\n', "\r\n"));
    not_kept("改行コードだけが違う", &w, &[]);
    w.write(STORY, story(SCENE));
    rewrite(&w);
    not_kept("--no-initial", &w, &["--no-initial"]);
    not_kept("--check", &w, &["--check"]);

    let w = project();
    w.init_git("a@example.com").commit_all("台本の無いコミット");
    w.write(STORY, story(SCENE));
    not_kept("コミットしていない", &w, &[]);
    let w = project();
    w.write(STORY, story(SCENE));
    not_kept("git のリポジトリではない", &w, &[]);
}

#[test]
fn ac_0020_34_no_image() {
    let w = committed(&story(WITH_IMAGE));
    w.write(STORY, story(SCENE));
    let out = run(&w, &["--no-voice", STORY]);
    let made = [INITIAL, "demo/story-STORY-0001.html"].map(|path| has(&w, path));
    println!("実際: 初期版の台本、最新の HTML があるか={made:?}");
    assert!(out.stdout.contains("[エラー] 初期版を残せません：初期版の画像 demo/assets/a.png"));
    assert_eq!((made, out.code), ([false, true], 1));
}

#[test]
fn ac_0020_53_keep_date() {
    let w = committed(&story(&format!("date: 2026-01-02\n{SCENE}")));
    rewrite(&w);
    run(&w, &["--no-voice", STORY]);
    let kept = w.read(INITIAL);
    let dates: Vec<&str> = kept.lines().filter(|line| line.starts_with("date:")).collect();
    println!("実際: date={dates:?}");
    assert_eq!(dates, ["date: 2026-01-02"]);
}

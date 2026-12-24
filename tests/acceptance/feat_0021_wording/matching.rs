//! 候補の表示と、語の照合。

use super::*;

#[test]
fn ac_0021_01_found() {
    let w = Workspace::empty();
    let path = "spec/stories/STORY-0001.yaml";
    let content = "format: sdh/story@1\nid: STORY-0001\nas: 司書\nwant: 設定ファイルを写した\n";
    w.write(path, content);
    let out = run(&w, &[]);
    let lines: Vec<&str> = out.stdout.lines().collect();
    let advice = lines[0].strip_prefix("spec/stories/STORY-0001.yaml:4: 「写し」→ ").unwrap();
    assert!(advice.contains("コピー"), "{advice}");
    assert!(lines.len() == 2 && lines[1].starts_with("言い換えの候補：1 か所"));
    assert_eq!((out.code, w.read(path).as_str()), (0, content));
}

#[test]
fn ac_0021_02_not_found() {
    let w = Workspace::empty();
    w.write("spec/field.yaml", "contexts: [main]\n");
    let out = run(&w, &[]);
    assert_eq!((out.stdout.as_str(), out.code), ("無理に和語にした言い方は見つかりませんでした\n", 0));
}

#[test]
fn ac_0021_03_unreadable() {
    let out = run(&Workspace::empty(), &["none.md"]);
    assert!(out.stderr.contains("none.md を読めません") && out.code == 2);
    assert!(!out.stdout.contains("言い換えの候補") && !out.stdout.contains("見つかりませんでした"));
}

#[test]
fn ac_0021_04_longest() {
    let found = found_in("a.md", "設定ファイルを写した。\n写し漏れが無い。関係の矢印と、版の印。\n");
    assert_eq!(found, ["a.md:1 写し", "a.md:2 写し漏れ", "a.md:2 版", "a.md:2 印"]);
}

#[test]
fn ac_0021_05_except() {
    let text = "足し算\n出版\n第 2 版\nキャッシュが効く\n回帰テスト\n地震の揺れ\n腐敗防止層\n";
    assert!(found_in("a.md", text).is_empty());
}

#[test]
fn ac_0021_08_strings() {
    let w = Workspace::empty();
    w.write("a.rs", "// 写した\nlet c = '\"';\nlet s = \"写した\";\n").write("a.py", "# 写した\ns = '写した'\n");
    assert_eq!(found(&run(&w, &["a.rs", "a.py"])), ["a.rs:3 写し", "a.py:2 写し"]);
}

#[test]
fn ac_0021_09_html() {
    let html = "<script>\nlet s = '写した';\n</script>\n<style>\np::after { content: '写した' }\n</style>\n<p title=\"写した\">\n写した</p>\n";
    assert_eq!(found_in("a.html", html), ["a.html:8 写し"]);
}

#[test]
fn ac_0021_18_partly_unreadable() {
    let w = Workspace::empty();
    w.write("a.md", "写した\n").write("b.md", b"\xff\xfe");
    let out = run(&w, &["none.md", "a.md", "b.md"]);
    assert!(out.stdout.starts_with("a.md:1:") && !out.stdout.contains("言い換えの候補："));
    assert!(out.stderr.contains("none.md を読めません") && out.stderr.contains("b.md を読めません") && out.code == 2);
}

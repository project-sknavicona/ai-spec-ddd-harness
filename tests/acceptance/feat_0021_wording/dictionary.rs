//! 案件の辞書と、辞書の一覧。

use super::*;

const PROJECT: &str = ".sdh/wording.yaml";
const LEDGER: &str = "format: sdh/wording@1\nallow: [写し]\nwords:\n  - { avoid: [台帳], use: 一覧 }\n";

#[test]
fn ac_0021_10_allow_add() {
    let w = Workspace::empty();
    w.write(PROJECT, LEDGER).write("a.md", "写しと台帳\n");
    let out = run(&w, &["a.md"]);
    assert_eq!(found(&out), ["a.md:1 台帳"]);
    assert!(out.stdout.contains("「台帳」→ 一覧\n"));
}

#[test]
fn ac_0021_11_broken() {
    for content in ["{", "format: sdh/wording@9\n"] {
        let w = Workspace::empty();
        w.write(PROJECT, content);
        let out = run(&w, &[]);
        assert!(out.stderr.contains(PROJECT) && out.code == 2, "{content}");
    }
}

#[test]
fn ac_0021_12_list() {
    let w = Workspace::empty();
    w.write(PROJECT, "format: sdh/wording@1\nwords:\n  - { avoid: [台帳], use: 一覧 }\n");
    let out = run(&w, &["--list"]);
    let lines: Vec<&str> = out.stdout.lines().collect();
    println!("実際: 語群の数={}", lines.len());
    assert!(lines.len() > 40 && out.code == 0);
    assert_eq!(lines.last(), Some(&"台帳 → 一覧"), "使い分けが無ければ括弧を付けない");
    for line in &lines {
        let (words, replacement) = line.split_once(" → ").unwrap();
        assert!(words.split('・').all(|word| !word.is_empty()) && !replacement.is_empty(), "{line}");
        assert!(!replacement.contains("（）"), "{line}");
    }
    assert!(lines.iter().any(|line| line.ends_with('）')), "使い分けは括弧に入れる");
}

#[test]
fn ac_0021_19_not_utf8() {
    let w = Workspace::empty();
    w.write("spec/field.yaml", "写した\n");
    let without = run(&w, &[]);
    w.write(PROJECT, b"\xff\xfe");
    let with = run(&w, &[]);
    assert_eq!(with, without);
    assert!(!with.stderr.contains(PROJECT) && with.code == 0);
}

//! 調べるファイルの選び方。

use super::*;

fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

/// 拡張子に合わせて、辞書の語を文字列か本文に入れた内容。
fn code(path: &str) -> &'static str {
    if path.ends_with(".html") || path.ends_with(".htm") { "<p>写した</p>\n" } else { "x = \"写した\"\n" }
}

#[test]
fn ac_0021_06_scope() {
    let w = Workspace::empty();
    let documents = ["spec/field.yaml", "spec/detail/a.md", "demo/product.yaml"];
    for path in documents {
        w.write(path, "写した\n");
    }
    w.write("src/a.rs", code("a.rs"));
    let all = set(&[&documents[..], &["src/a.rs"]].concat());
    assert_eq!(files(&run(&w, &[])), all);
    assert_eq!(files(&run(&w, &["--docs"])), set(&documents));
    assert_eq!(files(&run(&w, &["--code"])), set(&["src/a.rs"]));
    assert_eq!(files(&run(&w, &["--docs", "--code"])), all);
}

/// どのファイルも、--code の対象にならないことを確かめる。
fn expect_skipped(paths: &[String]) {
    let w = Workspace::empty();
    for path in paths {
        w.write(path, code(path));
    }
    let out = run(&w, &["--code"]);
    assert_eq!((files(&out), out.code), (BTreeSet::new(), 0));
    // 名前で除いたのであって、語が無いからではない
    let named: Vec<&str> = paths.iter().map(String::as_str).collect();
    assert_eq!(files(&run(&w, &named)).len(), paths.len());
}

#[test]
fn ac_0021_07_skip() {
    let paths = [
        "node_modules/a.js", "target/a.rs", "dist/a.js", "docs/a.py", ".cache/a.py", "tests/a.rs", "a_test.go", "a.test.ts", "test_a.py",
        "ATest.java",
    ];
    expect_skipped(&strings(&paths));
}

#[test]
fn ac_0021_15_skip_all() {
    let folders = [
        "node_modules", "vendor", "target", "dist", "build", "out", "bin", "obj", "demo", "docs", "testdata", "__pycache__", ".cache",
        "src/test", "src/tests", "src/testdata", "src/__tests__", "src/spec",
    ];
    let names = ["a_test.py", "a.test.js", "a.spec.js", "test_a.py", "ATest.java", "ATests.java"];
    let paths = folders.iter().map(|folder| format!("{folder}/a.py")).chain(names.iter().map(|name| format!("src/{name}")));
    expect_skipped(&paths.collect::<Vec<_>>());
}

#[test]
fn ac_0021_14_extensions() {
    let searched = [
        "go", "rs", "js", "mjs", "cjs", "ts", "jsx", "tsx", "java", "kt", "kts", "cs", "swift", "c", "h", "cc", "cpp", "hpp", "php", "dart",
        "scala", "vue", "svelte", "py", "rb", "sh", "bash", "ps1", "html", "htm",
    ];
    assert_eq!(searched.len(), 30);
    let w = Workspace::empty();
    for extension in searched.iter().chain(&["txt", "json", "md", "sql"]) {
        let path = format!("src/a.{extension}");
        w.write(&path, code(&path));
    }
    let out = run(&w, &["--code"]);
    let want: BTreeSet<String> = searched.iter().map(|extension| format!("src/a.{extension}")).collect();
    assert_eq!((files(&out), found(&out).len()), (want, 30));
}

#[test]
fn ac_0021_16_docs() {
    let searched =
        ["spec/stories/STORY-0001.yaml", "spec/field.yaml", "spec/contexts/a/model.yaml", "spec/detail/a.md", "demo/product.yaml"];
    let w = Workspace::empty();
    for path in searched.iter().chain(&["spec/decisions/ADR-0001-X.md", "README.md", "docs/a.md"]) {
        w.write(path, "写した\n");
    }
    assert_eq!(files(&run(&w, &["--docs"])), set(&searched));
}

#[test]
fn ac_0021_17_args_first() {
    let w = Workspace::empty();
    w.write("a.md", "写した\n").write("spec/field.yaml", "写した\n").write("src/a.rs", code("a.rs"));
    assert_eq!(found(&run(&w, &["--code", "--docs", "a.md"])), ["a.md:1 写し"]);
}

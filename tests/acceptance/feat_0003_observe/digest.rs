//! 検査範囲のコード全体のハッシュ値。

use sdh::observation::application::code_digest::code_digest;
use sdh::specification::application::load::load;

use super::observing::{field, project};
use crate::support::Workspace;

/// src/a.rs と src/b.rs をコミットした案件。.gitignore は src/kept.rs と src/gen.rs を対象にする。
fn two_files() -> Workspace {
    let scope = field(&[], "").replace("\"**\"", "src/**").replace("  readers:\n  contexts:\n", "");
    let files = [("src/a.rs", "fn a() {}\n"), ("src/b.rs", "fn b() {}\n"), ("README.md", "x\n"), (".gitignore", "src/kept.rs\nsrc/gen.rs\n")];
    let w = project(&scope, &files);
    w.init_git("a@example.com").commit_all("1");
    w
}

fn digest(w: &Workspace) -> String {
    code_digest(&load(w.path()).unwrap()).unwrap().as_str().to_string()
}

#[test]
fn ac_0003_56_code_value() {
    let found = digest(&two_files());
    println!("実際: コード全体のハッシュ値={found}");
    assert_eq!(found, "6ac54b7f345524fc759de62830e59839fc5bb0bc");
}

#[test]
fn ac_0003_57_code_change() {
    let changes: [(&str, bool, fn(&Workspace)); 6] = [
        ("src/b.rs を 1 文字変える", true, |w| { w.write("src/b.rs", "fn c() {}\n"); }),
        ("src/b.rs の名前を変える", true, |w| std::fs::rename(w.join("src/b.rs"), w.join("src/c.rs")).unwrap()),
        ("git に入れていないファイルを足す", true, |w| { w.write("src/n.rs", "fn n() {}\n"); }),
        (".gitignore の対象を git に入れる", true, |w| { w.write("src/kept.rs", "fn k() {}\n").git(&["add", "-f", "src/kept.rs"]); }),
        (".gitignore の対象を足す", false, |w| { w.write("src/gen.rs", "fn g() {}\n"); }),
        ("検査範囲の外を変える", false, |w| { w.write("README.md", "y\n"); }),
    ];
    for (name, want, change) in changes {
        let w = two_files();
        let before = digest(&w);
        change(&w);
        let changed = digest(&w) != before;
        println!("実際: {name}と値が変わる={changed}");
        assert_eq!(changed, want, "{name}");
    }
}

#[test]
fn ac_0003_58_code_crlf() {
    for (autocrlf, text_changes) in [("true", false), ("input", false), ("false", true)] {
        for (path, lf, crlf, want) in [
            ("src/a.rs", "fn a() {}\n", "fn a() {}\r\n", text_changes),
            ("src/bin.rs", "a\0b\n", "a\0b\r\n", true),
        ] {
            let w = two_files();
            w.git(&["config", "core.autocrlf", autocrlf]);
            let before = digest(w.write(path, lf));
            let changed = digest(w.write(path, crlf)) != before;
            println!("実際: core.autocrlf={autocrlf} の {path} の改行で値が変わる={changed}");
            assert_eq!(changed, want, "{autocrlf} {path}");
        }
    }
}

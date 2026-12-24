//! FEAT-0021-WORDING の受入テスト：言い換えの候補を示す（sdh wording）。

mod dictionary;
mod matching;
mod own_text;
mod targets;

use std::collections::BTreeSet;

use sdh::showcase::presentation::wording::wording;

use super::support::{Output, Workspace, strings};

/// sdh wording を、案件 w をルートにして実行する。結果を「実際:」の行に出す。
fn run(w: &Workspace, args: &[&str]) -> Output {
    let (mut stdout, mut stderr) = (vec![], vec![]);
    let code = wording(&strings(&[&["--root", w.path().to_str().unwrap()], args].concat()), &mut stdout, &mut stderr);
    let text = |bytes| String::from_utf8(bytes).unwrap();
    let out = Output { code, stdout: text(stdout), stderr: text(stderr) };
    println!("実際: sdh wording {args:?} の終了コード={}\n実際: 標準出力={}\n実際: 標準エラー={}", out.code, out.stdout, out.stderr);
    out
}

/// 候補を「ファイル:行 語」の形で返す。出た順。
fn found(out: &Output) -> Vec<String> {
    let line = |line: &str| {
        let (place, rest) = line.split_once(": 「")?;
        Some(format!("{place} {}", rest.split_once('」')?.0))
    };
    out.stdout.lines().filter_map(line).collect()
}

/// 候補の出たファイル。
fn files(out: &Output) -> BTreeSet<String> {
    found(out).iter().map(|line| line.split(':').next().unwrap().to_string()).collect()
}

/// 1 つのファイルだけの案件で、そのファイルを引数に渡す。
fn found_in(path: &str, content: &str) -> Vec<String> {
    let w = Workspace::empty();
    w.write(path, content);
    found(&run(&w, &[path]))
}

//! FEAT-0018-CONTRACT の受入テスト：ファイルを書くときの約束。

mod handover;
mod listed;
mod output;

use sdh::gate::presentation::contract::contract;

use crate::support::{Output, Workspace, strings};

const EXAMPLE: &str = "21-decisions";
const ORDER: &str = "src/ordering/domain/order.go";

/// 案件 w のルートを渡して、sdh contract を呼ぶ。
fn run(w: &Workspace, args: &[&str]) -> Output {
    raw(&[&["--root", w.path().to_str().unwrap()], args].concat())
}

fn raw(args: &[&str]) -> Output {
    let (mut out, mut err) = (vec![], vec![]);
    let code = contract(&strings(args), &mut out, &mut err);
    let output = Output { code, stdout: String::from_utf8(out).unwrap(), stderr: String::from_utf8(err).unwrap() };
    println!("実際: contract {args:?} 終了コード={} 標準出力={} 標準エラー={}", output.code, output.stdout, output.stderr);
    output
}

/// ファイル 1 つの約束の文字。
fn text(w: &Workspace, file: &str) -> String {
    let output = run(w, &[file]);
    assert_eq!((output.code, output.stderr.as_str()), (0, ""));
    output.stdout
}

#[track_caller]
fn has(text: &str, parts: &[&str]) {
    parts.iter().for_each(|part| assert!(text.contains(part), "「{part}」が無い：{text}"));
}

#[track_caller]
fn has_not(text: &str, parts: &[&str]) {
    parts.iter().for_each(|part| assert!(!text.contains(part), "「{part}」がある：{text}"));
}

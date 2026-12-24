//! 資料とデモ（showcase）のプレゼンテーション層：コマンドの引数を読み、結果を表示し、終了コードを返す。
//!
//! どの関数も、サブコマンドの名前より後ろの引数と、標準出力・標準エラーを受け取る。
//!
//! | コマンド | 関数 |
//! |---|---|
//! | `sdh demo` | [`demo::demo`]（VOICEVOX の処理が使う環境の値も受け取る） |
//! | `sdh explain` | [`explain_command::explain`]（ほかに、判定の結果を作る関数も受け取る） |
//! | `sdh wording` | [`wording::wording`] |
//!
//! 確認の資料（`sdh explain`）の HTML は、設計資料を [`explain`]、入口のページを [`portal`] が作り、[`pages`] がまとめる。
//! サーバーの応答は [`site`]、zip は [`export`] が作る。

pub mod demo;
pub mod explain;
pub mod explain_command;
pub mod export;
pub mod pages;
pub mod portal;
pub mod site;
pub mod wording;

use crate::foundation::domain::args::ParsedArgs;

/// 成功。
const EXIT_OK: i32 = 0;
/// 誤りのある台本か、作れないものがあった。
const EXIT_FAIL: i32 = 1;
/// 使い方の誤りか、実行できない状態。
const EXIT_USAGE: i32 = 2;

/// どのコマンドにもある、案件のルートを渡すオプションの説明。
const ROOT_HELP: &str = "リポジトリの根";

/// 引数のファイルを、案件のルートからの `/` 区切りのパスに直す。
fn given_paths(given: &ParsedArgs) -> Vec<String> {
    given.positional().iter().map(|path| path.trim_start_matches("./").replace('\\', "/")).collect()
}

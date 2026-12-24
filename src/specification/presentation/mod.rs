//! 仕様（specification）のプレゼンテーション層：コマンドの引数を読み、結果を表示し、終了コードを返す。
//!
//! どの関数も、サブコマンドの名前より後ろの引数と、標準出力・標準エラーを受け取る。
//!
//! | コマンド | 関数 |
//! |---|---|
//! | `sdh init` | [`init::init`] |
//! | `sdh new <種類>` | [`new::new_element`] |
//! | `sdh story [list]`・`sdh story tree` | [`story::story`] |
//! | `sdh external list` | [`external::external`] |
//! | `sdh migrate` | [`migrate::migrate`] |

pub mod external;
pub mod init;
pub mod migrate;
pub mod new;
pub mod story;

use std::io::Write;
use std::path::Path;

use crate::foundation::domain::args::ParsedArgs;
use crate::specification::application::load::{LoadedSpec, load};

/// 成功。
const EXIT_OK: i32 = 0;
/// 結果が不合格か、処理できないものがあった。
const EXIT_FAIL: i32 = 1;
/// 使い方の誤りか、実行できない状態。
const EXIT_USAGE: i32 = 2;

/// どのコマンドにもある、案件のルートを渡すオプションの説明。
const ROOT_HELP: &str = "リポジトリの根";

/// 引数のルートから仕様を読む。spec/ が無ければ、その旨を表示して None を返す（終了コードは [`EXIT_USAGE`]）。
fn load_or_report(given: &ParsedArgs, stderr: &mut dyn Write) -> Option<LoadedSpec> {
    match load(Path::new(given.text("root"))) {
        Ok(loaded) => Some(loaded),
        Err(e) => {
            let _ = writeln!(stderr, "{e}。--root でリポジトリの根を指定してください");
            None
        }
    }
}

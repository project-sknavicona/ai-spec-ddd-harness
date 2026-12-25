//! 観測（observation）のプレゼンテーション層：コマンドの引数を読み、結果を表示し、終了コードを返す。
//!
//! | コマンド | 関数 |
//! |---|---|
//! | `sdh observe` | [`observe::observe`] |
//! | `sdh visual verify`・`sdh visual plan` | [`visual::visual`] |

pub mod observe;
pub mod visual;

use std::io::Write;
use std::path::Path;

use crate::foundation::domain::args::ParsedArgs;
use crate::specification::application::load::{LoadedSpec, load};

/// 成功。
const EXIT_OK: i32 = 0;
/// 誤りのある目視があった。
const EXIT_FAIL: i32 = 1;
/// 使い方の誤りか、実行できない状態。
const EXIT_USAGE: i32 = 2;

/// 案件のルートを渡すオプションの説明。
const ROOT_HELP: &str = "リポジトリの根";

/// 引数のルートから仕様を読む。spec/ が無ければ、その旨を表示して None を返す（終了コードは [`EXIT_USAGE`]）。
fn load_or_report(given: &ParsedArgs, stderr: &mut dyn Write) -> Option<LoadedSpec> {
    load(Path::new(given.text("root"))).map_err(|e| writeln!(stderr, "{e}。--root でリポジトリの根を指定してください")).ok()
}

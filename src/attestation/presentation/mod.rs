//! 受領証（attestation）のプレゼンテーション層：コマンドの引数を読み、結果を表示し、終了コードを返す。
//!
//! どの関数も、サブコマンドの名前より後ろの引数と、標準出力・標準エラーを受け取る。
//!
//! | コマンド | 関数 |
//! |---|---|
//! | `sdh attest` | [`attest::attest`]（観測事実を渡すテストは [`attest::attest_observed`]） |
//! | `sdh env attest` | [`env_attest::attest`] |
//! | `sdh recheck` | [`recheck::recheck`] |

pub mod attest;
pub mod env_attest;
pub mod recheck;

/// 成功。
const EXIT_OK: i32 = 0;
/// テストが失敗したか、照合できなかった。
const EXIT_FAIL: i32 = 1;
/// 使い方の誤りか、実行できない状態。
const EXIT_USAGE: i32 = 2;

/// どのコマンドにもある、案件のルートを渡すオプションの説明。
const ROOT_HELP: &str = "リポジトリの根";

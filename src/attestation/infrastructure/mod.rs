//! 受領証（attestation）のインフラストラクチャー層：受領証のファイル、テストのコマンド、ツールが書いたファイルを扱う。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 受領証を保存する・読む | [`receipt_files::save`]・[`receipt_files::load`]・[`receipt_files::load_all`] |
//! | テストのコマンドを実行する | [`test_command::run`] |
//! | 実行の後に書かれた JUnit の XML を読む | [`junit_files::read_since`] |
//! | パスを直すのに使う、案件の場所を調べる | [`project_location::project_paths`] |

pub mod junit_files;
pub mod project_location;
pub mod receipt_files;
pub mod test_command;

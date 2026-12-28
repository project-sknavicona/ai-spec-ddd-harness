//! 受領証（attestation）のインフラストラクチャー層：受領証のファイル、テストのコマンド、ツールが書いたファイルを扱う。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 受領証を保存する・読む | [`receipt_files::save`]・[`receipt_files::load`]・[`receipt_files::load_all`] |
//! | テストのコマンドを実行する | [`test_command::run`] |
//! | 環境の記録を保存する・読む | [`environment_files::save`]・[`environment_files::load`] |
//! | 実行の後に書かれた JUnit の XML を読む | [`junit_files::read_since`]（書かれた時刻と一緒にすべて読むのは [`junit_files::read_all`]） |
//! | パスを直すのに使う、案件の場所を調べる | [`project_location::project_paths`] |

pub mod environment_files;
pub mod go_module;
pub mod junit_files;
pub mod project_location;
pub mod receipt_files;
pub mod test_command;

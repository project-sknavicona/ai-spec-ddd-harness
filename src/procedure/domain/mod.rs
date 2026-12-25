//! 手順の文書（README.md・docs/・skills/・agents/）が、実際にあるものだけを指しているかを調べる。
//! ファイルは読まない。文書の内容と、実際にあるものの一覧を引数で受け取る（POL-0901-LIST-GIVEN）。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 文書を読む | [`document::ProcedureDocument`] |
//! | 実際にあるコマンドとオプションの一覧を作る | [`command_list::CommandList`] |
//! | 実際にあるファイル・見出し・skill・エージェントの一覧を作る | [`plugin_contents::PluginContents`] |
//! | 文書が指すものを一覧と照合する | [`reference_check::unknown_commands`]・[`reference_check::unknown_options`]・[`reference_check::missing_files`]・[`reference_check::wrong_names`] |
//! | 文書が載せている一覧を取り出す | [`catalog`] |

pub mod catalog;
pub mod command_line;
pub mod command_list;
pub mod document;
pub mod plugin_contents;
pub mod reference_check;

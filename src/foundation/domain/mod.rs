//! 共通基盤のドメイン層：値だけを受け取って計算する処理。ファイル・環境変数・時刻・git には触れない。
//! 業務の規則（法則・工程・記録の意味）は置かない（POL-0101-NO-RULE、ADR-0001-ONE-WAY）。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | JSON の値を組み立てる | [`json::JsonValue`]・[`json::ToJson`]・[`json_map!`](crate::json_map)（キーを並べ替える表） |
//! | JSON を文字列にする | [`json::compact_escaped`]・[`json::compact`]・[`json::pretty`]・[`json::pretty_escaped`]（使い分けは json の先頭の表） |
//! | JSON を読む | [`json_read::parse`] |
//! | YAML を行番号つきで読む | [`yaml_node::parse`]・[`yaml_node::Node`]。Markdown の先頭の YAML は [`yaml_node::front_matter`] |
//! | YAML を構造体に読み込む | [`yaml_fields!`](crate::yaml_fields)・[`yaml_decode::from_str`]・[`yaml_decode::FromNode`] |
//! | 引用符の無い値の型を調べる | [`yaml_scalar::resolve_int`]・[`yaml_scalar::resolve_float`]・[`yaml_scalar::resolve_bool`] |
//! | YAML を書く | [`yaml_write::YamlValue`]・[`yaml_write::emit`] |
//! | ハッシュ値を求める | [`digest::blob_id`]（git のブロブ ID）・[`digest::sha256_hex`]・[`digest::sha256_labeled`]・[`digest::Sha1Hasher`]（続けて足す） |
//! | 改行の違いを除いて比較する | [`digest::lf`]・[`digest::same_text`] |
//! | / 区切りのパスを扱う | [`path::base`]・[`path::dir`]・[`path::ext`]・[`path::clean`]・[`path::relative_to`] |
//! | パスをパターンと照合する | [`path::match_glob`]（* は / を越えない）・[`path::match_path`]（** が使える） |
//! | メッセージの中で文字列を引用する | [`text::quote`]。バイトの位置から行番号を求めるのは [`text::line_at`] |
//! | コマンドの引数を読む | [`args::CommandOptions`]・[`args::ParsedArgs`] |
//! | 日付と日時の形を調べる | [`date::is_date`]・[`date::parse_rfc3339`]・[`date::floor_to_second`] |
//! | git を差し替えられる形で受け取る | [`git::GitCommand`]。リポジトリの最上位からのパスを直すのは [`git::under`] |
//! | go.mod の module を読む | [`go_mod::module_path`] |
//! | GitHub Actions のイベントと注記 | [`github::CommitRange`]・[`github::parse_event`]・[`github::annotation`] |
//!
//! ファイル・git の実行・時刻は、[`crate::foundation::infrastructure`] にある。

pub mod args;
pub mod date;
pub mod digest;
pub mod git;
pub mod github;
pub mod go_mod;
pub mod json;
pub mod json_read;
pub mod path;
pub mod text;
pub mod yaml_decode;
pub mod yaml_node;
pub mod yaml_scalar;
pub mod yaml_write;

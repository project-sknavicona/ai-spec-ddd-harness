//! 仕様（specification）のドメイン層：仕様の書式と、その検査。ファイルには触れず、読む手段
//! （[`project_files::ProjectFiles`]）と値を受け取って計算する。
//! 案件のフォルダーから読む入口は、[`crate::specification::application`] にある。
//!
//! | 知りたいこと | 使うもの |
//! |---|---|
//! | 仕様の全体（集約 Spec） | [`spec::Spec`]。1 つのファイルは [`document::Document`]（値・パス・もとの中身・YAML の木） |
//! | 各ファイルの項目 | [`harness`]・[`field`]・[`context_map`]（用語集も）・[`model`]・[`flow`]・[`feature`]・[`project_law`]（手本コードも）・[`change`]（観測記録と ADR も）・[`target`]（目標としきい値）・[`story`] |
//! | 要素の位置・要素のあるファイル | [`position::Positions`]・[`spec::Spec::file_of`]・[`spec::Spec::position_of_id`] |
//! | 形の誤り（SPEC-SCHEMA・SPEC-ID・SPEC-RATIONALE） | [`position::Problem`]。形は [`spec::Spec::read`]、語彙・ID・参照は [`reference_check::check_references`] |
//! | ID の番号の部分・キーワード、受入基準の ID | [`identifier::number_part`]・[`identifier::keyword`]・[`identifier::AcceptanceId`] |
//! | 書ける値の一覧、根拠の呼び名、バージョンの比較 | [`vocabulary`] |
//! | 組み込みの法則の一覧と、検査範囲が選んだ法則 | [`builtin_law`]・[`spec::Spec::selected_laws`] |
//! | 外部のコピーのハッシュ値と、公開するイベント | [`published::Snapshot`]・[`published::SnapshotDigest`]・[`published::PublishedEvent`]。一覧は [`external_status::external_copies`] |
//! | 外部のコピーを更新するワークフロー | [`spec::Spec::refresh_workflow`] |
//! | 未観測にするファイル（format が無い） | [`spec::Spec::unformatted`] |
//! | 工程の順、工程成果物の名前と入るファイル | [`bundle::Stage`]・[`bundle::BundleName`]・[`bundle::Bundle`]・[`bundle::bundle_names`]・[`bundle::feature_files`]・[`bundle::stage_of_file`] |
//! | ファイルのハッシュ値 | [`content_digest::ContentDigest`]・[`content_digest::FileDigest`] |
//! | 詳細の先頭の YAML と、もとのファイルのハッシュ値 | [`detail::read_details`] |
//! | 記録・受領証・資料・デモの保存先、AI の書き込みを拒否する一覧、受領証を引き継げる一覧 | [`record_place`] |
//! | YAML のコメント | [`comments::comments_at`]・[`comments::comment_above_id`] |
//! | 環境契約、前提の文の比較、古いとみなす日数、環境の名前の形 | [`environment::EnvironmentContract`]・[`environment::same_statement`]・[`environment::is_environment_name`] |
//! | 渡された ID（番号だけでもよい）に当たるストーリー | [`spec::Spec::stories_of`] |
//! | ストーリーの木 | [`story_tree`] |
//! | 新しい ID の番号・ひな型・形式の移行 | [`numbering`]・[`templates`]・[`migration`] |
//! | 案件のルート | [`project_root::find_root`] |

#[macro_use]
pub mod schema;

pub mod builtin_law;
pub mod bundle;
pub mod change;
pub mod comments;
pub mod content_digest;
pub mod context_map;
pub mod detail;
pub mod document;
pub mod environment;
pub mod external_status;
pub mod feature;
pub mod field;
pub mod flow;
pub mod harness;
pub mod identifier;
pub mod migration;
pub mod model;
pub mod numbering;
pub mod position;
pub mod principle;
pub mod project_files;
pub mod project_law;
pub mod project_root;
pub mod published;
pub mod record_place;
pub mod reference_check;
pub mod refresh_workflow;
pub mod spec;
pub mod story;
pub mod story_tree;
pub mod target;
pub mod templates;
pub mod vocabulary;

//! 仕様（specification）のアプリケーション層：案件のフォルダーから仕様を読み、作り、移す。
//! 後のコンテキストは、ここから仕様を受け取り、値の意味は [`crate::specification::domain`] を参照する。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 案件の仕様を読む | [`load::load`] → [`load::LoadedSpec`]（仕様・ルート・形の誤り） |
//! | 形・語彙・ID・参照の誤りをすべて得る | [`load::LoadedSpec::all_problems`] |
//! | 工程成果物に入るファイルと、そのハッシュ値を得る | [`bundles::collect`]・[`bundles::digests`] |
//! | 詳細の先頭の YAML を読む | [`details::details`] |
//! | 案件のルートを、今のフォルダーから探す | [`project_root::find_project_root`] |
//! | ひな型を作る | [`create::init`]・[`create::create`] |
//! | 形式を移す | [`migrate::migrate_all`] |

pub mod bundles;
pub mod create;
pub mod details;
pub mod load;
pub mod migrate;
pub mod project_root;

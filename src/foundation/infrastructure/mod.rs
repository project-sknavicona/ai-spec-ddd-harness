//! 共通基盤のインフラストラクチャー層：ファイル・git の実行・時刻・環境変数を扱う処理。
//! 業務の規則（法則・工程・記録の保存先）は置かない（POL-0101-NO-RULE、ADR-0001-ONE-WAY）。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 案件のパスを組み立てる | [`files::join`]・[`files::relative`]（`/` 区切りの相対パスとの変換） |
//! | ファイルを探す | [`files::glob`]（パターン）・[`files::walk`]（フォルダーの中すべて） |
//! | ファイルを書く | [`files::write`]（親のフォルダーも作る）・[`files::write_if_missing`]・[`files::replace`]（作りかけを残さない） |
//! | 一時フォルダーを使う | [`temp_dir::TempDir`]（使い終わると消える） |
//! | git を実行する | [`git::run`]・[`git::run_bytes`]・[`git::runner`]（差し替えられる形で渡す） |
//! | 案件のファイルのハッシュ値を求める | [`git::file_blob_id`]（改行の設定に従う） |
//! | git の履歴と変更を調べる | [`git::head`]・[`git::commit_id`]・[`git::last_author`]・[`git::first_commit_date`]・[`git::is_dirty`]・[`git::uncommitted`]・[`git::same_as_head`] |
//! | マージの途中を調べる | [`git::is_merging`]・[`git::merge_in_progress`]・[`git::unmerged_files`]・[`git::resolved_files`]・[`git::same_as`] |
//! | 過去のファイルを取り出す | [`git::blob_text`]（ブロブ ID から）・[`git::file_at`]（コミットとパスから）・[`git::export_tree`]（一時フォルダーへ全部） |
//! | 現在の時刻を読む | [`clock::now_rfc3339`]・[`clock::now_rfc3339_nanos`]・[`clock::today`]・[`clock::now`] |
//! | GitHub Actions の情報を読む | [`github::running_in_actions`]・[`github::event_range`]・[`github::read_event_range`] |
//!
//! git が無いか、git のリポジトリでないときは、異常終了せずに Err・None・空を返す（POL-0104-GIT-OPTIONAL）。
//! ネットワークには接続しない（POL-0105-NO-NETWORK）。

pub mod clock;
pub mod files;
pub mod git;
pub mod github;
pub mod temp_dir;

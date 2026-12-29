//! 確認の資料（`sdh explain`）の HTML。受け取った値だけを表示し、ファイル・git・時刻には触れない（方針 ShowOnly）。
//! 値は [`Materials`](crate::showcase::domain::materials::Materials) で受け取る。
//!
//! | ページ（サーバーの URL） | 作る関数 |
//! |---|---|
//! | 仕様の全体像（`/spec/`） | [`index::index_page`]。表の行は [`index::IndexRow::new`] |
//! | 要判断事項の一覧（変更要求は `/b/`、全工程は `/j/`） | [`sheet::sheet_page`]・[`sheet::combined::combined_sheet`] |
//! | 要チェック項目（`/c/`） | [`sheet::checks::checks_page`] |
//! | 概要（`/s/`） | [`overview::overview_page`] |
//! | 全文（`/d/`） | [`detail::detail_page`]、基点と見比べるなら [`detail::compared_page`]。ページの分け方は [`parts::detail_parts`] |
//! | 原文（`/r/`）、設計判断の記録（`/a/`）、目視の結果（`/v/`） | [`record_pages`] |
//! | 資料の案内（`/m/`） | [`page_map::map_page`] |
//! | ストーリーのページの枠と図（`/st/`） | [`story::story_page_shell`]・[`story::story_figure`] |
//!
//! | できたページに足すもの | 使うもの |
//! |---|---|
//! | 先頭の知らせ | [`frame::with_notice`] |
//! | 工程ごとの一覧へのリンクを、全工程の一覧へ変える | [`frame::link_to_combined_sheet`] |
//! | ID の説明、使い方の案内 | [`id_tips::with_id_tips`]・[`guide::guide_html`] |
//! | 検索の索引（`/search.js`） | [`search::entries`]・[`search::index_js`] |
//! | 図の読み上げに要る音声の一覧 | [`figure::spoken::figure_voices`] |
//!
//! | 部品 | 使うもの |
//! |---|---|
//! | 値を HTML・URL に入れる形にする | [`escape`]・[`multiline`] |
//! | 表示名と短い説明 | [`labels`]・[`context_view`] |
//! | YAML のコメントを説明として出す | [`yaml_notes`] |
//! | 本文を書き足しながら、場所と目次を集める | [`writer::PageWriter`] |
//! | 用語の説明と、ID のリンク | [`terms`] |
//! | 読む量 | [`amount`] |
//! | AI に任せた作業の、人の承諾の案内 | [`acceptance`] |
//! | 図 | [`figure`]・[`workflow`] |
//! | 前回との見比べ | [`diff`] |

pub mod acceptance;
pub mod amount;
pub mod context_view;
pub mod detail;
pub mod diff;
pub mod escape;
pub mod figure;
pub mod frame;
pub mod guide;
pub mod id_tips;
pub mod index;
pub mod labels;
pub mod multiline;
pub mod overview;
pub mod page_map;
pub mod parts;
pub mod record_pages;
pub mod search;
pub mod sheet;
pub mod story;
pub mod terms;
pub mod workflow;
pub mod writer;
pub mod yaml_notes;

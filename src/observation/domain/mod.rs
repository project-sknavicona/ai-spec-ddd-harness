//! 観測（observation）のドメイン層。
//!
//! | ファイル | 内容 |
//! |---|---|
//! | [`fact`] | 集約 `Fact`（観測事実）、種類 `FactKind`、出どころ `Origin`、証拠 `Evidence`、位置 `SourceLocation`、`FactId`、並べ替え `sort_facts` |
//! | [`unobserved`] | `Unobserved`（未観測） |
//! | [`source_digest`]・[`code_digest`] | 出典のファイルのハッシュ値と、検査範囲のコード全体のハッシュ値 |
//! | [`acceptance_id`] | テストに書かれた受入基準の ID |
//! | [`source_files`] | ソースを読む手段の約束 `SourceFiles` |
//! | [`code_scope`] | 検査範囲のファイル `CodeScope` と、コンテキスト・層 `CodePlace` |
//! | [`encoding`] | 文字コードの変換 |
//! | [`spec_facts`] | 仕様から作る観測事実 |
//! | [`reading`] | 言語ごとのコード解析 |
//! | [`visual_entry`] | 集約 `VisualEntry`（目視 1 件）、状態 `VisualStatus`、失効 `Stale` と、その検査 |
//! | [`visual_plan`] | 目視をする部分（`sdh visual plan`） |

pub mod acceptance_id;
pub mod code_digest;
pub mod code_scope;
pub mod encoding;
pub mod fact;
pub mod reading;
pub mod source_digest;
pub mod source_files;
pub mod spec_facts;
pub mod unobserved;
pub mod visual_entry;
pub mod visual_plan;

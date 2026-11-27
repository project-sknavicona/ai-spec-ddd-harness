//! spec/ の仕様を読み込み、形を検査する。

mod load;
pub mod schema;
mod types;
mod validate;

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

pub use load::{NoSpec, load};
pub use types::*;
pub use validate::*;

/// 読み込みと形の検査で見つかった問題。法則が指摘に変える。
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    /// SPEC-SCHEMA / SPEC-ID / SPEC-RATIONALE
    pub law: String,
    /// リポジトリの根からの相対パス（/ 区切り）
    pub file: String,
    pub line: usize,
    pub message: String,
}

/// 仕様の要素の位置。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos {
    pub file: String,
    pub line: usize,
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 { write!(f, "{}", self.file) } else { write!(f, "{}:{}", self.file, self.line) }
    }
}

/// 読み込んだ 1 つのファイル。
#[derive(Debug, Clone)]
pub struct Doc<T> {
    /// リポジトリの根からの相対パス
    pub path: String,
    pub bytes: Vec<u8>,
    pub value: T,
}

/// spec/ 一式を読み込んだもの。
#[derive(Debug, Clone)]
pub struct Spec {
    /// リポジトリの根（spec/ の親）
    pub root: PathBuf,
    pub harness: Option<Doc<Harness>>,
    pub field: Option<Doc<Field>>,
    pub context_map: Option<Doc<ContextMap>>,
    pub glossary: Option<Doc<Glossary>>,
    pub models: Vec<Doc<Model>>,
    pub flows: Vec<Doc<Flow>>,
    pub features: Vec<Doc<Feature>>,
    pub laws: Option<Doc<Laws>>,
    pub polestars: Option<Doc<Polestars>>,
    pub changes: Vec<Doc<Change>>,
    pub observations: Vec<Doc<Observation>>,
    /// 形を定めていないので形の検査をしなかったファイル。
    pub unchecked: Vec<String>,
    /// ID を持つ要素の位置。ID が重複するときは最初のもの。
    pub id_pos: BTreeMap<String, Pos>,
    /// ID ごとのすべての位置（重複の検査に使う）。
    pub id_all: BTreeMap<String, Vec<Pos>>,
    /// 名前で呼ぶ要素の位置。キーは「種類:名前」（最初に見つかったもの）と、「種類:名前@ファイル」（ファイルごと）。
    pub name_pos: BTreeMap<String, Pos>,
}

impl Spec {
    /// ID ごとのすべての位置（重複の検査用）。
    pub fn all_ids(&self) -> &BTreeMap<String, Vec<Pos>> {
        &self.id_all
    }
}

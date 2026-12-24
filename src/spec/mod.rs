//! spec/ の仕様を読み込み、形を検査する。

mod load;
pub mod schema;
mod types;
mod validate;

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

pub use load::{NoSpec, front_matter, load};
pub use types::*;
pub use validate::*;

/// ID の後ろに付ける、何のための要素かを表すキーワード（英大文字で始まる語を - でつなぐ。例：DOOD、SELF-UPDATE）。
pub const ID_KEYWORD: &str = r"[A-Z][A-Z0-9]*(?:-[A-Z][A-Z0-9]*)*";

/// ID の核（種類と番号）。後ろのキーワードを除く（FEAT-0009-DOOD → FEAT-0009、AC-0009-01-SOCKET → AC-0009-01）。
/// テストの名前やコメントは核だけで受入基準を指せるので、テストと仕様は核で結ぶ。
pub fn id_core(id: &str) -> &str {
    let mut end = 0usize;
    let mut pos = 0usize;
    for (i, seg) in id.split('-').enumerate() {
        if i > 0 && seg.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            break;
        }
        end = pos + seg.len();
        pos = end + 1;
    }
    &id[..end]
}

/// ID のキーワード（無ければ空）。
pub fn id_keyword(id: &str) -> &str {
    let c = id_core(id);
    id.get(c.len() + 1..).unwrap_or("")
}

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
    /// 品質の目標。format の無い旧いファイルは読まず、unchecked に入れる。
    pub quality: Option<Doc<Quality>>,
    /// 運用の項目。format の無い旧いファイルは読まず、unchecked に入れる。
    pub operations: Option<Doc<Operations>>,
    pub models: Vec<Doc<Model>>,
    pub flows: Vec<Doc<Flow>>,
    pub features: Vec<Doc<Feature>>,
    pub laws: Option<Doc<Laws>>,
    pub polestars: Option<Doc<Polestars>>,
    pub changes: Vec<Doc<Change>>,
    pub observations: Vec<Doc<Observation>>,
    /// ストーリー（誰として・何をしたい・なぜなら）。作るものの出発点。
    pub stories: Vec<Doc<Story>>,
    /// 設計判断（ADR）のうち、先頭に YAML のあるもの。YAML の無い ADR は、sdh コマンドは読まない。
    /// Doc の bytes は ADR のファイル全体で、YAML の行番号はファイルの行番号に揃えてある。
    pub decisions: Vec<Doc<Decision>>,
    /// 外部のシステムの約束の写し（context-map.yaml の external.snapshot）の、今のハッシュ値（sha256:<16 進>）。
    /// キーは写しのパス。読めない（無い）写しは None。置き場所の誤ったパスは読まない（SPEC-SCHEMA が指摘する）。
    pub snapshots: BTreeMap<String, Option<String>>,
    /// 外部の写しのうち、ほかの案件の model.yaml のものから読んだ、公開するイベント。キーは写しのパス。
    pub published: BTreeMap<String, Vec<crate::published::Event>>,
    /// 外部の写しを取り直すワークフローのパス（forge::refresh_workflow）。無ければ None。
    pub refresh_workflow: Option<String>,
    /// format が無いので形の検査をしなかったファイル（形を決める前に書かれた quality.yaml・operations.yaml）。
    pub unchecked: Vec<String>,
    /// ID を持つ要素の位置。ID が重複するときは最初のもの。
    pub id_pos: BTreeMap<String, Pos>,
    /// ID ごとのすべての位置（重複の検査に使う）。
    pub id_all: BTreeMap<String, Vec<Pos>>,
    /// 名前で呼ぶ要素の位置。キーは「種類:名前」（最初に見つかったもの）と、「種類:名前@ファイル」（ファイルごと）。
    pub name_pos: BTreeMap<String, Pos>,
}

impl Spec {
    /// 目標（品質の目標と運用の項目）を、置いてあるファイルと一緒に、ファイル・並びの順で返す。
    pub fn targets(&self) -> Vec<(&str, &Target)> {
        let mut out = vec![];
        if let Some(q) = &self.quality {
            out.extend(q.value.goals.iter().map(|t| (q.path.as_str(), t)));
        }
        if let Some(o) = &self.operations {
            out.extend(o.value.items.iter().map(|t| (o.path.as_str(), t)));
        }
        out
    }

    /// 使っている外部の公開契約の名前と、それを使うコンテキスト（書いた順）。
    /// field.yaml の external_contracts と、context-map.yaml の external（使うのは、関係の下流）から集める。
    pub fn used_contracts(&self) -> Vec<(&str, Vec<&str>)> {
        let mut out: Vec<(&str, Vec<&str>)> = vec![];
        for c in self.field.iter().filter_map(|f| f.value.external_contracts.as_ref()).flatten() {
            out.push((&c.name, c.contexts.iter().map(String::as_str).collect()));
        }
        if let Some(cm) = &self.context_map {
            for c in cm.value.contexts.iter().filter(|c| c.external.is_some()) {
                out.push((&c.name, cm.value.relations.iter().filter(|r| r.upstream == c.name).map(|r| r.downstream.as_str()).collect()));
            }
        }
        out
    }

    /// 公開契約の名前と、関わるコンテキスト。使っている外部のものと、このシステムが公開しているもの（受け持つコンテキスト）。
    pub fn contracts(&self) -> Vec<(&str, Vec<&str>)> {
        let mut out = self.used_contracts();
        for c in self.context_map.iter().filter_map(|m| m.value.public_contracts.as_ref()).flatten() {
            out.push((&c.name, c.contexts.iter().map(String::as_str).collect()));
        }
        out
    }

    /// ID ごとのすべての位置（重複の検査用）。
    pub fn all_ids(&self) -> &BTreeMap<String, Vec<Pos>> {
        &self.id_all
    }
}

#[cfg(test)]
mod id_tests {
    use super::{id_core, id_keyword};

    #[test]
    fn keyword_is_split_from_the_numbered_core() {
        assert_eq!(id_core("FEAT-0009-DOOD"), "FEAT-0009");
        assert_eq!(id_keyword("FEAT-0009-DOOD"), "DOOD");
        assert_eq!(id_core("AC-0009-01-SOCKET-GID"), "AC-0009-01");
        assert_eq!(id_keyword("AC-0009-01-SOCKET-GID"), "SOCKET-GID");
        assert_eq!(id_core("REQ-0001-05"), "REQ-0001-05");
        assert_eq!(id_keyword("REQ-0001-05"), "");
        assert_eq!(id_core("ADR-0001"), "ADR-0001");
    }
}

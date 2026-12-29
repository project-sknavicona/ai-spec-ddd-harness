//! 審査・承認（confirmation）と判定（verdict）から受け取る値。

use std::collections::BTreeMap;
use std::path::Path;

use crate::gate::domain::stage_order::ConfirmedStages;
use crate::specification::application::load::LoadedSpec;
use crate::verdict::domain::finding::Finding;

/// マージの途中の、確認の記録 1 つの決まった内容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergedContent {
    /// ブロブ ID。ファイルが無いことに決まれば None
    Decided(Option<String>),
    /// 読めない記録があって決められない。その理由
    Undecided(String),
}

/// フックの判定に使う、ほかのコンテキストの結果。
pub trait GateInputs {
    /// 案件の、審査・承認の状態。
    fn confirmed<'s>(&'s self, loaded: &'s LoadedSpec) -> Box<dyn ConfirmedStages + 's>;

    /// path の記録が、委任と合議の記録から確かめ直して正しい、sdh panel の書いた記録か。
    /// 合議の記録と、合議で通った審査・承認の記録が対象。人の記録は偽にする。
    fn is_panel_record(&self, loaded: &LoadedSpec, path: &str) -> bool;

    /// path の記録が [`GateInputs::is_panel_record`] かを、YAML として読めない記録があって確かめられなければ、そのパスと理由。
    fn unreadable_record(&self, loaded: &LoadedSpec, path: &str) -> Option<String>;

    /// 相手のコミットが 1 つの git のマージの途中なら、確認の記録のパスと、決まった内容。途中でなければ None。
    fn merged_records(&self, root: &Path) -> Option<BTreeMap<String, MergedContent>>;

    /// 今の内容を判定した指摘のうち、最後のコミットに無かったもの（警告を含む）。
    /// git が無いか、コミットが無くて比べられなければ None。
    fn new_findings(&self, root: &Path) -> Option<Vec<Finding>>;
}

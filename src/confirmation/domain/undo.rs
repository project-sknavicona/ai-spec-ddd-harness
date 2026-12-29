//! 審査・承認の取り消し（INV-0605-UNDO）。
//! 1 回の確認が書く記録は同じ日時を持つので、日時で 1 回の確認を見分け、いちばん新しい確認から戻す。

use super::delegation::DelegationRecords;
use super::panel::{PANEL_BY, Panel};
use super::signoff::Signoff;
use crate::foundation::domain::digest::same_text;

/// 1 回の確認を取り消す計画。
#[derive(Debug, Clone, PartialEq)]
pub struct UndoPlan {
    /// 取り消す確認の日時と、確認した人
    pub at: String,
    pub by: String,
    pub files: Vec<UndoFile>,
    /// 削除する対処の、記録のファイルと件数
    pub resolutions: Vec<(String, usize)>,
}

/// 戻す記録のファイル。
#[derive(Debug, Clone, PartialEq)]
pub struct UndoFile {
    pub path: String,
    pub current: Signoff,
    /// 戻す先。無ければ、記録を削除する
    pub previous: Option<PreviousRecord>,
}

/// git の履歴にある、前の記録。
#[derive(Debug, Clone, PartialEq)]
pub struct PreviousRecord {
    pub content: Vec<u8>,
    pub record: Signoff,
}

/// 記録のうち、いちばん新しい確認のもの。日時・日時の文字列の順に比較し、読めない日時は最も古いとみなす。
pub fn newest(records: &[(String, Signoff)]) -> Option<&Signoff> {
    records.iter().map(|(_, r)| r).max_by_key(|r| (r.time(), r.at.as_str()))
}

/// 履歴の版（新しい順。そのコミットで消えていれば None）から、今の記録の 1 つ前の版の位置を求める。
/// 取り消しで戻した記録は、履歴に何度も現れる。新しい版の前を見ると、取り消した記録に戻るので、いちばん古い版の前を見る。
pub fn previous_version(versions: &[Option<Vec<u8>>], current: &[u8]) -> usize {
    let is_current = |version: &Option<Vec<u8>>| version.as_deref().is_some_and(|content| same_text(content, current));
    versions.iter().rposition(is_current).map_or(0, |oldest| oldest + 1)
}

impl UndoPlan {
    /// 取り消せる人。合議で書いた記録は、AI に任せた人。分からなければ空。
    /// 同じ確認の、通った合議が残っていれば、それが指す委任で決める。無ければ、日時以前でいちばん新しい委任で決める。
    pub fn owner<'a>(&'a self, delegations: Option<&'a DelegationRecords>, panels: &[Panel]) -> &'a str {
        if self.by != PANEL_BY {
            return &self.by;
        }
        let Some(delegations) = delegations else { return "" };
        let is_ground = |panel: &&Panel| self.files.iter().any(|file| panel.passed_at(&file.current.bundle, &self.at));
        let ground = panels.iter().filter(is_ground).find_map(|panel| delegations.made_for(&panel.story, &panel.delegation));
        ground.map(|d| d.by.as_str()).or_else(|| delegations.owner_at(&self.at)).unwrap_or("")
    }
}

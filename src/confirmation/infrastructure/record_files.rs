//! 確認の記録のファイルの読み書き。読めない理由の文と、書き出すバイト列は、0.9.19 と同じにする。
//! ただし、0.9.19 の書き方では読み直しても元に戻らない、改行を含む文字列は除く（POL-0102-SAME-BYTES）。

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::confirmation::domain::delegation::DelegationRecords;
use crate::confirmation::domain::panel::Panel;
use crate::confirmation::domain::resolution::ResolutionRecords;
use crate::confirmation::domain::restart::RestartRecords;
use crate::confirmation::domain::review::Review;
use crate::confirmation::domain::risk::RiskRecords;
use crate::confirmation::domain::signoff::{Signoff, record_file};
use crate::confirmation::domain::waiver::WaiverRecords;
use crate::foundation::domain::yaml_decode::{FromNode, from_str};
use crate::foundation::domain::yaml_write::{YamlValue, emit};
use crate::foundation::infrastructure::files;
use crate::specification::domain::bundle::BundleName;
use crate::specification::domain::record_place::{
    ACCEPTANCES_FILE, APPROVALS_DIR, DELEGATIONS_FILE, EXAMINATIONS_DIR, PANELS_DIR, RESOLUTIONS_DIR, RESTARTS_FILE, REVIEWS_DIR, RISKS_FILE,
};
use crate::verdict::domain::confirmed::SignoffKind;

/// 案件の、確認の記録のファイル。
#[derive(Debug, Clone)]
pub struct RecordFiles {
    root: PathBuf,
}

/// 記録のファイルの中身を読む。
fn decode<T: FromNode>(rel: &str, content: &[u8]) -> Result<T, String> {
    from_str(&String::from_utf8_lossy(content)).map_err(|e| format!("{rel} を読めません: {e}"))
}

/// 記録に書いてある工程成果物の名前 name の、記録のファイルの場所。今は使わない前の版の名前（`feature:FEAT-0012` など）でもよい。
pub fn named_file(dir: &str, name: &str) -> String {
    format!("{dir}/{}.yaml", name.replace(':', "-"))
}

impl RecordFiles {
    pub fn new(root: &Path) -> RecordFiles {
        RecordFiles { root: root.to_path_buf() }
    }

    /// 記録を読む。ファイルが無ければ None。
    fn read<T: FromNode>(&self, rel: &str) -> Result<Option<T>, String> {
        match std::fs::read(files::join(&self.root, rel)) {
            Ok(content) => decode(rel, &content).map(Some),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    /// 記録を書き、そのパスを返す。
    fn write(&self, rel: &str, value: &YamlValue) -> Result<String, String> {
        files::write(&files::join(&self.root, rel), emit(value)).map_err(|e| e.to_string())?;
        Ok(rel.to_string())
    }

    /// 審査か承認の記録。
    pub fn signoff(&self, kind: SignoffKind, bundle: &BundleName) -> Result<Option<Signoff>, String> {
        self.read(&record_file(kind, bundle))
    }

    /// パスを指定して、審査か承認の記録を読む。
    pub fn signoff_at(&self, rel: &str) -> Result<Option<Signoff>, String> {
        self.read(rel)
    }

    /// 審査と承認の記録のうち、読めるもの。
    pub fn signoffs_of(&self, bundle: &BundleName) -> Vec<Signoff> {
        [SignoffKind::Examination, SignoffKind::Approval].into_iter().filter_map(|kind| self.signoff(kind, bundle).ok().flatten()).collect()
    }

    pub fn save_signoff(&self, bundle: &BundleName, record: &Signoff) -> Result<String, String> {
        self.write(&record_file(record.signoff_kind(), bundle), &record.to_yaml())
    }

    /// 案件のすべての審査・承認の記録と、そのパス。審査、承認の順。1 つでも読めなければ Err。
    pub fn all_signoffs(&self) -> Result<Vec<(String, Signoff)>, String> {
        let paths = [EXAMINATIONS_DIR, APPROVALS_DIR].map(|dir| self.records_in(dir)).concat();
        paths.into_iter().map(|rel| self.read_listed(&rel).map(|record| (rel, record))).collect()
    }

    /// フォルダーの中の記録のパス。
    fn records_in(&self, dir: &str) -> Vec<String> {
        files::glob(&self.root, &format!("{dir}/*.yaml"))
    }

    /// 一覧にあったファイルを読む。無くなっていても、誤りにする。
    fn read_listed<T: FromNode>(&self, rel: &str) -> Result<T, String> {
        let content = std::fs::read(files::join(&self.root, rel)).map_err(|e| format!("{rel} を読めません: {e}"))?;
        decode(rel, &content)
    }

    pub fn waivers(&self) -> Result<WaiverRecords, String> {
        self.read::<WaiverRecords>(ACCEPTANCES_FILE)?.unwrap_or_default().checked()
    }

    pub fn save_waivers(&self, records: &WaiverRecords) -> Result<String, String> {
        self.write(ACCEPTANCES_FILE, &records.to_yaml())
    }

    /// 容認したリスクの記録。ファイルが無ければ空の記録。
    pub fn risks(&self) -> Result<RiskRecords, String> {
        self.read::<RiskRecords>(RISKS_FILE)?.unwrap_or_default().checked()
    }

    pub fn save_risks(&self, records: &RiskRecords) -> Result<String, String> {
        self.write(RISKS_FILE, &records.to_yaml())
    }

    /// 工程成果物の、対処の記録。ファイルが無ければ空の記録。
    pub fn resolutions(&self, bundle: &BundleName) -> Result<ResolutionRecords, String> {
        Ok(self.read(&bundle.record_file(RESOLUTIONS_DIR))?.unwrap_or_else(|| ResolutionRecords::empty(bundle)))
    }

    pub fn save_resolutions(&self, bundle: &BundleName, records: &ResolutionRecords) -> Result<String, String> {
        self.write(&bundle.record_file(RESOLUTIONS_DIR), &records.to_yaml())
    }

    /// 案件のすべての対処の記録と、そのパス。
    pub fn all_resolutions(&self) -> Result<Vec<(String, ResolutionRecords)>, String> {
        self.records_in(RESOLUTIONS_DIR).into_iter().map(|rel| self.read_listed(&rel).map(|records| (rel, records))).collect()
    }

    /// 対処の記録を、パスを指定して書き直す。空になったら、ファイルを削除する。
    pub fn rewrite_resolutions(&self, rel: &str, records: &ResolutionRecords) -> Result<(), String> {
        if records.entries.is_empty() { self.remove(rel) } else { self.write(rel, &records.to_yaml()).map(|_| ()) }
    }

    pub fn review(&self, bundle: &BundleName) -> Result<Option<Review>, String> {
        self.read(&bundle.record_file(REVIEWS_DIR))
    }

    pub fn save_review(&self, bundle: &BundleName, review: &Review) -> Result<String, String> {
        self.write(&bundle.record_file(REVIEWS_DIR), &review.to_yaml())
    }

    pub fn panel(&self, bundle: &BundleName) -> Result<Option<Panel>, String> {
        self.read(&bundle.record_file(PANELS_DIR))
    }

    /// パスを指定して、合議の記録を読む。
    pub fn panel_at(&self, rel: &str) -> Result<Option<Panel>, String> {
        self.read(rel)
    }

    pub fn save_panel(&self, bundle: &BundleName, panel: &Panel) -> Result<String, String> {
        self.write(&bundle.record_file(PANELS_DIR), &panel.to_yaml())
    }

    pub fn delegations(&self) -> Result<DelegationRecords, String> {
        Ok(self.read(DELEGATIONS_FILE)?.unwrap_or_default())
    }

    pub fn save_delegations(&self, records: &DelegationRecords) -> Result<String, String> {
        self.write(DELEGATIONS_FILE, &records.to_yaml())
    }

    /// 見直しの記録。ファイルが無ければ空の記録。
    pub fn restarts(&self) -> Result<RestartRecords, String> {
        self.read::<RestartRecords>(RESTARTS_FILE)?.map_or_else(|| Ok(RestartRecords::default()), RestartRecords::checked)
    }

    pub fn save_restarts(&self, records: &RestartRecords) -> Result<String, String> {
        self.write(RESTARTS_FILE, &records.to_yaml())
    }

    /// 記録に、git の衝突の印が残っているか。
    pub fn has_conflict_marker(&self, rel: &str) -> bool {
        let content = std::fs::read(files::join(&self.root, rel)).unwrap_or_default();
        content.split(|byte| *byte == b'\n').any(|line| line.starts_with(b"<<<<<<<"))
    }

    /// 記録を、決まったバイト列（前の版や、マージで決まった内容）にする。
    pub fn restore(&self, rel: &str, content: &[u8]) -> Result<(), String> {
        files::write(&files::join(&self.root, rel), content).map_err(|e| e.to_string())
    }

    pub fn remove(&self, rel: &str) -> Result<(), String> {
        std::fs::remove_file(files::join(&self.root, rel)).map_err(|e| e.to_string())
    }
}

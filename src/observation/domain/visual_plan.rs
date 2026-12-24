//! 目視をする部分：目視が無いか、古いファイル。

use std::collections::{BTreeMap, BTreeSet};

use super::code_scope::CodeScope;
use super::source_digest::SourceDigest;
use super::source_files::SourceFiles;
use super::visual_entry::{VisualEntry, VisualStatus};
use crate::foundation::domain::json::{JsonValue, ToJson};
use crate::specification::domain::field::Reader;

/// 目視をする理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualNeed {
    /// 目視が無い
    Missing,
    /// 目視が古い
    Stale,
}

impl VisualNeed {
    pub fn name(self) -> &'static str {
        match self {
            VisualNeed::Missing => "no_visual",
            VisualNeed::Stale => "stale",
        }
    }
}

/// 目視をするファイル 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualTask {
    pub file: String,
    /// 今のハッシュ値。目視の evidence.digest に、このまま書く
    pub digest: SourceDigest,
    pub need: VisualNeed,
}

impl ToJson for VisualTask {
    fn to_json(&self) -> JsonValue {
        JsonValue::object([
            ("file", JsonValue::str(&self.file)),
            ("digest", JsonValue::str(self.digest.as_str())),
            ("reason", JsonValue::str(self.need.name())),
        ])
    }
}

/// 目視をするファイルを、パスの順に返す。
///
/// - 読み方が目視（`by: visual`）の拡張子のファイルで、有効な目視が 1 つも無いもの
/// - 古い目視があるもの。読み方と検査範囲は問わない
pub fn visual_plan(sources: &dyn SourceFiles, scope: &CodeScope, readers: &[Reader], entries: &[VisualEntry]) -> Vec<VisualTask> {
    let extensions: Vec<String> = readers.iter().filter(|r| r.by == "visual").flat_map(|r| &r.extensions).map(|x| x.to_lowercase()).collect();
    let is_visual = |file: &str| extensions.iter().any(|x| file.to_lowercase().ends_with(x.as_str()));
    let fresh: BTreeSet<&str> = entries.iter().filter(|e| e.status() == VisualStatus::Fresh).map(VisualEntry::source).collect();
    let missing = scope.files().iter().filter(|file| is_visual(file) && !fresh.contains(file.as_str()));
    let missing = missing.filter_map(|file| Some((file.as_str(), (VisualNeed::Missing, SourceDigest::of(&sources.read(file)?)))));
    let mut needs: BTreeMap<&str, (VisualNeed, SourceDigest)> = missing.collect();
    needs.extend(entries.iter().filter_map(|e| Some((e.source(), (VisualNeed::Stale, e.stale()?.current.clone())))));
    needs.into_iter().map(|(file, (need, digest))| VisualTask { file: file.to_string(), digest, need }).collect()
}

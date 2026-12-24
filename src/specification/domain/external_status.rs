//! 外部の仕様書のコピーの一覧と、仕様が前提にする値との比較（sdh external list）。

use super::published::is_snapshot_path;
use super::spec::Spec;

/// コピーの状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyStatus {
    /// 仕様の前提どおり
    Unchanged,
    /// 仕様の前提と違う
    Changed,
    /// コピーが無い
    Missing,
    /// 保存場所が spec/external/ の下でない。読まない
    InvalidPlace,
}

impl CopyStatus {
    /// JSON に出す名前。
    pub fn name(self) -> &'static str {
        match self {
            CopyStatus::Unchanged => "ok",
            CopyStatus::Changed => "changed",
            CopyStatus::Missing => "missing",
            CopyStatus::InvalidPlace => "invalid",
        }
    }
}

/// 外部のシステム 1 つの、コピーの状態。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalCopy {
    pub context: String,
    pub provider: String,
    pub version: String,
    pub snapshot: String,
    /// 取得元。書いていなければ空
    pub source: String,
    /// 仕様に書いてあるハッシュ値
    pub digest: String,
    /// コピーの今のハッシュ値。読めなければ空
    pub actual: String,
    pub status: CopyStatus,
}

/// 外部のシステムを、context-map.yaml に書いた順に並べる。
pub fn external_copies(spec: &Spec) -> Vec<ExternalCopy> {
    let contexts = spec.context_map.iter().flat_map(|m| &m.value.contexts);
    contexts
        .filter_map(|c| c.external.as_ref().map(|e| (c, e)))
        .map(|(context, external)| {
            let actual = spec.snapshots.get(&external.snapshot).and_then(|s| s.digest.as_ref());
            let status = match actual {
                _ if !is_snapshot_path(&external.snapshot) => CopyStatus::InvalidPlace,
                None => CopyStatus::Missing,
                Some(digest) if digest.as_str() == external.digest => CopyStatus::Unchanged,
                Some(_) => CopyStatus::Changed,
            };
            ExternalCopy {
                context: context.name.clone(),
                provider: external.provider.clone(),
                version: external.version.clone(),
                snapshot: external.snapshot.clone(),
                source: external.source.clone(),
                digest: external.digest.clone(),
                actual: actual.map(ToString::to_string).unwrap_or_default(),
                status,
            }
        })
        .collect()
}

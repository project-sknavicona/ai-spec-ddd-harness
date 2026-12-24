//! 公開するイベントと、外部の仕様書のコピーのハッシュ値。
//!
//! 相手が sdh の案件なら、相手の model.yaml をそのままコピーにする。このときは公開するイベント（`published: true`）だけを
//! 取り出してハッシュ値を求めるので、相手が公開しない部分を直しても、値は変わらない。

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

use super::model::Model;
use crate::foundation::domain::digest::sha256_labeled;
use crate::foundation::domain::json::{self, JsonValue};
use crate::foundation::domain::yaml_decode::FromNode;
use crate::foundation::domain::yaml_node::{self, Kind};

/// 外部のシステムの仕様書のコピーを置く場所。
pub const EXTERNAL_DIR: &str = "spec/external/";

static DIGEST_FORM: LazyLock<Regex> = LazyLock::new(|| Regex::new("^sha256:[0-9a-f]{64}$").expect("ハッシュ値の正規表現は正しい"));

/// コピーのパスが、[`EXTERNAL_DIR`] の下を指しているか。`..` や絶対パスは使えない。
pub fn is_snapshot_path(path: &str) -> bool {
    path.strip_prefix(EXTERNAL_DIR).is_some_and(|rest| !rest.contains('\\') && rest.split('/').all(|part| !matches!(part, "" | "." | "..")))
}

/// ほかの案件が使えるように公開したイベント。並べる順は、コンテキスト・名前・バージョン・項目の順。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PublishedEvent {
    pub context: String,
    pub name: String,
    pub version: i64,
    /// 項目の名前と型（書いた順）
    pub fields: Vec<(String, String)>,
}

impl PublishedEvent {
    /// `コンテキスト.名前` の形。
    pub fn qualified_name(&self) -> String {
        format!("{}.{}", self.context, self.name)
    }

    fn to_json(&self) -> JsonValue {
        let field = |(name, kind): &(String, String)| JsonValue::object([("name", JsonValue::str(name)), ("type", JsonValue::str(kind))]);
        JsonValue::object([
            ("context", JsonValue::str(&self.context)),
            ("name", JsonValue::str(&self.name)),
            ("version", JsonValue::Int(self.version)),
            ("fields", JsonValue::Array(self.fields.iter().map(field).collect())),
        ])
    }
}

/// model.yaml の公開するイベント（決まった順）。
pub fn published_events(model: &Model) -> Vec<PublishedEvent> {
    let mut events: Vec<PublishedEvent> = model
        .events
        .iter()
        .filter(|e| e.published)
        .map(|e| PublishedEvent {
            context: model.context.clone(),
            name: e.name.clone(),
            version: i64::from(e.version),
            fields: e.fields.iter().map(|f| (f.name.clone(), f.r#type.clone())).collect(),
        })
        .collect();
    events.sort();
    events
}

/// コピーが sdh の model.yaml（format が `sdh/model@…`）なら、公開するイベントを読む。ほかの形なら None。
fn events_in_copy(content: &[u8]) -> Option<Vec<PublishedEvent>> {
    let top = yaml_node::parse(std::str::from_utf8(content).ok()?).ok()??;
    let is_model = top.kind == Kind::Map && top.get("format").is_some_and(|n| n.kind == Kind::Scalar && n.value.starts_with("sdh/model@"));
    is_model.then(|| published_events(&Model::from_node(&top, &mut vec![])))
}

/// 外部の仕様書のコピーのハッシュ値（`sha256:<16 進 64 桁>`）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotDigest(String);

impl SnapshotDigest {
    /// ファイル全体の値。改行は直さない。
    pub fn of_content(content: &[u8]) -> SnapshotDigest {
        SnapshotDigest(sha256_labeled(content))
    }

    /// 公開するイベントだけの値。決まった形の JSON にしてから求める。
    pub fn of_events(events: &[PublishedEvent]) -> SnapshotDigest {
        let list = JsonValue::Array(events.iter().map(PublishedEvent::to_json).collect());
        SnapshotDigest(sha256_labeled(json::pretty(&list).as_bytes()))
    }

    /// 仕様に書いた値が、ハッシュ値の形をしているか。
    pub fn is_well_formed(written: &str) -> bool {
        DIGEST_FORM.is_match(written)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SnapshotDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 外部の仕様書のコピー 1 つを読んだ結果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// 今のハッシュ値。コピーが無いか読めなければ None
    pub digest: Option<SnapshotDigest>,
    /// コピーがほかの案件の model.yaml なら、公開するイベント
    pub events: Option<Vec<PublishedEvent>>,
}

impl Snapshot {
    /// コピーの中身から求める。None は、読めなかったコピー。
    pub fn of(content: Option<&[u8]>) -> Snapshot {
        let Some(content) = content else { return Snapshot::default() };
        let events = events_in_copy(content);
        let digest = events.as_deref().map_or_else(|| SnapshotDigest::of_content(content), SnapshotDigest::of_events);
        Snapshot { digest: Some(digest), events }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_paths() {
        for (path, ok) in [
            ("spec/external/a.yaml", true),
            ("spec/external/a/b.json", true),
            ("spec/external/", false),
            ("spec/external/../a", false),
            ("spec/external//a", false),
            ("spec/external/a\\b", false),
            ("/spec/external/a", false),
        ] {
            assert_eq!(is_snapshot_path(path), ok, "{path}");
        }
    }
}

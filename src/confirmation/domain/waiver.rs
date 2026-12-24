//! 集約 Waiver：人が理由を書いて警告を受け容れた記録（spec/acceptances.yaml）。

use super::signoff::RecordedFile;
use crate::foundation::domain::date::is_date;
use crate::foundation::domain::yaml_write::{YamlValue, emit};
use crate::specification::domain::bundle::{BundleName, current_name};
use crate::specification::domain::record_place::ACCEPTANCES_FILE;
use crate::verdict::domain::confirmed::WaiverEntry;

type ContentDigest = crate::specification::domain::content_digest::ContentDigest;
type WaiverKey = crate::verdict::domain::finding::WaiverKey;

const FORMAT: &str = "sdh/acceptances@1";

/// 警告 1 件の受容。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Waiver {
    pub law: String,
    /// 警告の先頭の位置
    pub trace: String,
    pub message: String,
    pub reason: String,
    /// どの工程成果物で確認するか。前の版の、機能ごとの名前のこともある
    pub bundle: String,
    pub by: String,
    pub at: String,
    /// 見直しの期限（YYYY-MM-DD。この日までは受容済み）。無ければ空
    pub until: String,
}

/// 受容の記録の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WaiverRecords {
    pub format: String,
    pub waivers: Vec<Waiver>,
}

crate::yaml_fields!(Waiver as "Acceptance" {
    law: "law",
    trace: "trace",
    message: "message",
    reason: "reason",
    bundle: "bundle",
    by: "by",
    at: "at",
    until: "until",
});
crate::yaml_fields!(WaiverRecords as "Acceptances" { format: "format", waivers: "acceptances" });

impl Waiver {
    pub fn key(&self) -> WaiverKey {
        WaiverKey::new(&self.law, &self.trace, &self.message)
    }

    /// 判定に渡す形。
    pub fn to_entry(&self) -> WaiverEntry {
        WaiverEntry { key: self.key(), reason: self.reason.clone(), until: self.until.clone() }
    }

    /// 期限は、あるときだけ書く。欄を足す前の版の受容と同じ中身になり、確認が失効しない。
    fn to_yaml(&self) -> YamlValue {
        let mut items: Vec<(&str, YamlValue)> = vec![
            ("law", self.law.as_str().into()),
            ("trace", self.trace.as_str().into()),
            ("message", self.message.as_str().into()),
            ("reason", self.reason.as_str().into()),
            ("bundle", self.bundle.as_str().into()),
            ("by", self.by.as_str().into()),
            ("at", self.at.as_str().into()),
        ];
        if !self.until.is_empty() {
            items.push(("until", self.until.as_str().into()));
        }
        YamlValue::map(items)
    }
}

impl WaiverRecords {
    /// 読んだ記録の期限を調べる。日付でない期限が 1 つでもあれば、記録の全体を使わない。
    pub fn checked(self) -> Result<WaiverRecords, String> {
        match self.waivers.iter().find(|w| !w.until.is_empty() && !is_date(&w.until)) {
            Some(w) => Err(format!("{ACCEPTANCES_FILE} を読めません: until（{}）が YYYY-MM-DD の日付ではありません（{} {}）", w.until, w.law, w.trace)),
            None => Ok(self),
        }
    }

    /// 受容を足す。同じ警告の前の受容は、置き換える。工程成果物の名前と鍵の順に並べる。
    pub fn replace(&mut self, waivers: Vec<Waiver>) {
        let renewed: Vec<WaiverKey> = waivers.iter().map(Waiver::key).collect();
        self.format = FORMAT.into();
        self.waivers.retain(|w| !renewed.contains(&w.key()));
        self.waivers.extend(waivers);
        self.waivers.sort_by(|a, b| (&a.bundle, a.key()).cmp(&(&b.bundle, b.key())));
    }

    pub fn to_yaml(&self) -> YamlValue {
        YamlValue::map([("format", self.format.as_str().into()), ("acceptances", YamlValue::Seq(self.waivers.iter().map(Waiver::to_yaml).collect()))])
    }

    /// 工程成果物に属する受容だけから求めたハッシュ値を、1 つのファイルとして返す。属する受容が無ければ None。
    /// 受容の記録の全体から求めると、別の工程成果物の受容を足しただけで、すべての確認が失効するため。
    pub fn digest_for(&self, bundle: &BundleName) -> Option<RecordedFile> {
        let name = bundle.to_string();
        let own: Vec<YamlValue> = self.waivers.iter().filter(|w| current_name(&w.bundle) == name).map(Waiver::to_yaml).collect();
        let digest = |own| ContentDigest::of(emit(&YamlValue::Seq(own)).as_bytes(), false);
        (!own.is_empty()).then(|| RecordedFile::new(&format!("{ACCEPTANCES_FILE}#{name}"), &digest(own)))
    }
}

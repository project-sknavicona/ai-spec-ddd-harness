//! 集約 Resolution：要判断事項を直したこと、またはそのままでよいとしたことの記録（spec/resolutions/）。
//! 項目がまた出たときに前の対処を示せるように、記録は足すだけで、書き換えない（INV-0615-APPEND-ONLY）。

use crate::foundation::domain::yaml_write::YamlValue;
use crate::specification::domain::bundle::BundleName;
use crate::verdict::domain::confirmed::SignoffKind;

type ResolutionKey = crate::verdict::domain::decision_point::resolution_key::ResolutionKey;

const FORMAT: &str = "sdh/resolutions@1";
/// 直した。
const HOW_FIXED: &str = "fixed";
/// そのままでよいとした。
const HOW_ACCEPTED: &str = "accepted";

/// 対処 1 件。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resolution {
    /// 項目の鍵
    pub key: String,
    /// 規則の名前
    pub rule: String,
    /// そのときの問い
    pub title: String,
    /// `fixed` か `accepted`
    pub how: String,
    /// 直した内容か、そのままでよい理由
    pub note: String,
    pub by: String,
    pub at: String,
    /// 記録したコマンド（`resolve`・`examine`・`approve`・`panel`）
    pub via: String,
}

/// 工程成果物 1 つの、対処の記録。古い順。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResolutionRecords {
    pub format: String,
    pub bundle: String,
    pub entries: Vec<Resolution>,
}

crate::yaml_fields!(Resolution {
    key: "key",
    rule: "rule",
    title: "title",
    how: "how",
    note: "note",
    by: "by",
    at: "at",
    via: "via",
});
crate::yaml_fields!(ResolutionRecords as "Resolutions" { format: "format", bundle: "bundle", entries: "entries" });

impl Resolution {
    fn new(how: &str, key: &ResolutionKey, title: &str, note: &str, by: &str, at: &str, via: &str) -> Resolution {
        Resolution {
            key: key.to_string(),
            rule: key.rule().into(),
            title: title.into(),
            how: how.into(),
            note: note.into(),
            by: by.into(),
            at: at.into(),
            via: via.into(),
        }
    }

    /// `sdh resolve` で残す、直したことの記録。
    pub fn fixed(key: &ResolutionKey, title: &str, note: &str, by: &str, at: &str) -> Resolution {
        Resolution::new(HOW_FIXED, key, title, note, by, at, "resolve")
    }

    /// そのままでよいとした記録。via は、確認したコマンドの名前。
    pub fn accepted(key: &ResolutionKey, title: &str, reason: &str, by: &str, at: &str, via: &str) -> Resolution {
        Resolution::new(HOW_ACCEPTED, key, title, reason, by, at, via)
    }

    pub fn is_accepted(&self) -> bool {
        self.how == HOW_ACCEPTED
    }

    /// 画面に出す、対処の種類。
    pub fn how_text(&self) -> &'static str {
        if self.how == HOW_FIXED { "直した" } else { "そのまま認めた" }
    }

    /// 日時 at の、人の審査・承認で残したものか。合議が残したものは含まない。
    fn was_left_by_signoff_at(&self, at: &str) -> bool {
        let by_person = [SignoffKind::Examination, SignoffKind::Approval].iter().any(|kind| kind.command() == self.via);
        self.at == at && self.is_accepted() && by_person
    }

    fn to_yaml(&self) -> YamlValue {
        let mut items: Vec<(&str, YamlValue)> =
            vec![("key", self.key.as_str().into()), ("rule", self.rule.as_str().into()), ("title", self.title.as_str().into()), ("how", self.how.as_str().into())];
        if !self.note.is_empty() {
            items.push(("note", self.note.as_str().into()));
        }
        items.extend([("by", self.by.as_str().into()), ("at", self.at.as_str().into()), ("via", self.via.as_str().into())]);
        YamlValue::map(items)
    }
}

impl ResolutionRecords {
    pub fn empty(bundle: &BundleName) -> ResolutionRecords {
        ResolutionRecords { format: FORMAT.into(), bundle: bundle.to_string(), entries: vec![] }
    }

    /// 項目の対処。古い順。
    pub fn of(&self, key: &ResolutionKey) -> Vec<&Resolution> {
        let key = key.to_string();
        self.entries.iter().filter(|r| r.key == key).collect()
    }

    /// 前にそのままでよいとした項目なら、その対処。直したのにまた出た項目は None（INV-0608-REASON-EACH）。
    pub fn settled(&self, key: &ResolutionKey) -> Option<&Resolution> {
        self.of(key).last().copied().filter(|last| last.is_accepted())
    }

    /// 対処を最後に足す。
    pub fn add(&mut self, bundle: &BundleName, new: Vec<Resolution>) {
        self.format = FORMAT.into();
        self.bundle = bundle.to_string();
        self.entries.extend(new);
    }

    /// 日時 at の審査・承認で残した対処の数。
    pub fn left_by_signoff_at(&self, at: &str) -> usize {
        self.entries.iter().filter(|r| r.was_left_by_signoff_at(at)).count()
    }

    /// 日時 at の審査・承認で残した対処を除く。
    pub fn remove_left_by_signoff_at(&mut self, at: &str) {
        self.entries.retain(|r| !r.was_left_by_signoff_at(at));
    }

    pub fn to_yaml(&self) -> YamlValue {
        YamlValue::map([
            ("format", self.format.as_str().into()),
            ("bundle", self.bundle.as_str().into()),
            ("entries", YamlValue::Seq(self.entries.iter().map(Resolution::to_yaml).collect())),
        ])
    }
}

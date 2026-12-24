//! 要判断事項ごとの対処の記録（spec/resolutions/<工程成果物>.yaml）。
//! 要判断事項（sdh コマンドの規則が見つけた、人が決めること）は、仕様から毎回作り直すので、それだけでは
//! 「前に同じ問題にどう対処したか」が残らない。そこで、項目ごとの対処を、消さずに足していく形で残す。
//!
//! - 直した（fixed）：仕様などを直して、項目に対処した。直した人（AI を含む）が `sdh resolve` で残す
//! - そのまま認めた（accepted）：直さずに、そのままでよいと決めた。人が `sdh examine`・`sdh approve` で残す
//!
//! 項目は「規則:本文の場所」（例：`F4:field-reader-go`）で見分ける。同じ項目がまた出たとき、要判断事項の一覧に前の対処を添える。

use crate::spec::Spec;
use crate::util::join;
use crate::yaml::Out;

pub const RESOLUTIONS_FORMAT: &str = "sdh/resolutions@1";
pub const RESOLUTIONS_DIR: &str = "spec/resolutions";
pub const HOW_FIXED: &str = "fixed";
pub const HOW_ACCEPTED: &str = "accepted";

/// 1 件の対処。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resolution {
    /// 項目の鍵（規則:本文の場所）
    pub key: String,
    /// 規則の名前（F4 など）
    pub rule: String,
    /// そのときの問い
    pub title: String,
    /// fixed（直した）・accepted（そのまま認めた）
    pub how: String,
    /// 何をどう直したか、または、そのままでよい理由
    pub note: String,
    pub by: String,
    pub at: String,
    /// 記録したコマンド（resolve・examine・approve）
    pub via: String,
}

crate::yaml_struct!(Resolution {
    key: String = "key",
    rule: String = "rule",
    title: String = "title",
    how: String = "how",
    note: String = "note",
    by: String = "by",
    at: String = "at",
    via: String = "via",
});

/// 工程成果物ごとの記録。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resolutions {
    pub format: String,
    pub bundle: String,
    pub entries: Vec<Resolution>,
}

crate::yaml_struct!(Resolutions { format: String = "format", bundle: String = "bundle", entries: Vec<Resolution> = "entries" });

impl Resolutions {
    pub fn to_yaml(&self) -> Out {
        let e = |r: &Resolution| {
            let mut kv = vec![
                ("key".to_string(), Out::Str(r.key.clone())),
                ("rule".into(), Out::Str(r.rule.clone())),
                ("title".into(), Out::Str(r.title.clone())),
                ("how".into(), Out::Str(r.how.clone())),
            ];
            if !r.note.is_empty() {
                kv.push(("note".into(), Out::Str(r.note.clone())));
            }
            kv.push(("by".into(), Out::Str(r.by.clone())));
            kv.push(("at".into(), Out::Str(r.at.clone())));
            kv.push(("via".into(), Out::Str(r.via.clone())));
            Out::Map(kv)
        };
        Out::Map(vec![
            ("format".into(), Out::Str(self.format.clone())),
            ("bundle".into(), Out::Str(self.bundle.clone())),
            ("entries".into(), Out::Seq(self.entries.iter().map(e).collect())),
        ])
    }

    /// その項目の対処（古い順）。
    pub fn of(&self, key: &str) -> Vec<&Resolution> {
        self.entries.iter().filter(|r| r.key == key).collect()
    }
}

/// 項目の鍵。
pub fn resolution_key(rule: &str, target: &str) -> String {
    format!("{rule}:{target}")
}

/// 記録の置き場所。
pub fn resolutions_path(bundle: &str) -> String {
    format!("{RESOLUTIONS_DIR}/{}.yaml", bundle.replace(':', "-"))
}

/// 記録を読む。無ければ空。
pub fn load_resolutions(root: &std::path::Path, bundle: &str) -> Result<Resolutions, String> {
    let rel = resolutions_path(bundle);
    match std::fs::read(join(root, &rel)) {
        Ok(b) => crate::yaml::from_str(&String::from_utf8_lossy(&b)).map_err(|e| format!("{rel} を読めません: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Resolutions { format: RESOLUTIONS_FORMAT.into(), bundle: bundle.into(), entries: vec![] }),
        Err(e) => Err(e.to_string()),
    }
}

/// 対処を足す（前の記録は消さない）。置き場所を返す。
pub fn add_resolutions(s: &Spec, bundle: &str, new: Vec<Resolution>) -> Result<String, String> {
    let mut r = load_resolutions(&s.root, bundle)?;
    r.format = RESOLUTIONS_FORMAT.into();
    r.bundle = bundle.into();
    r.entries.extend(new);
    let rel = resolutions_path(bundle);
    let abs = join(&s.root, &rel);
    if let Some(d) = abs.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&abs, crate::yaml::emit(&r.to_yaml())).map_err(|e| e.to_string())?;
    Ok(rel)
}

/// 対処の言い方。
pub fn how_text(how: &str) -> &'static str {
    if how == HOW_FIXED { "直した" } else { "そのまま認めた" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let r = Resolutions {
            format: RESOLUTIONS_FORMAT.into(),
            bundle: "field".into(),
            entries: vec![
                Resolution { key: "F4:field-reader-go".into(), rule: "F4".into(), title: "AI の読み取りを確認しますか".into(), how: HOW_FIXED.into(), note: "読み方を telescope にした".into(), by: "a@example.com".into(), at: "2026-12-01T09:00:00+09:00".into(), via: "resolve".into() },
                Resolution { key: "F4:field-reader-go".into(), rule: "F4".into(), title: "x".into(), how: HOW_ACCEPTED.into(), note: String::new(), by: "b@example.com".into(), at: "2026-12-02T09:00:00+09:00".into(), via: "approve".into() },
            ],
        };
        let y = crate::yaml::emit(&r.to_yaml());
        let back: Resolutions = crate::yaml::from_str(&y).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.of("F4:field-reader-go").len(), 2);
    }
}

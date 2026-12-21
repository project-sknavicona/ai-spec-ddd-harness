//! 公開の契約の書き出し（sdh publish）と読み込み。
//!
//! 複数の案件（リポジトリ）をまたぐとき、提供する側は、公開するイベント（model.yaml の published: true）を
//! この形で書き出す。利用する側は、それを外部のシステムの約束の写し（spec/external/）として取り込む。
//! 写しがこの形なら、EXTERNAL-PUBLISHED が、利用する側の uses と、提供する側の公開の契約を照合する。

use crate::gojson::{self, Value};
use crate::spec::Spec;

/// 書き出す形式の名前。
pub const FORMAT: &str = "sdh/published@1";

/// 公開するイベントの 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Event {
    pub context: String,
    pub name: String,
    pub version: i64,
    /// 項目の名前と型（書いた順）
    pub fields: Vec<(String, String)>,
}

impl Event {
    /// `コンテキスト.名前` の形。
    pub fn qualified(&self) -> String {
        format!("{}.{}", self.context, self.name)
    }
}

/// 仕様から、公開するイベントを集める（コンテキスト・名前の順）。
pub fn events(s: &Spec) -> Vec<Event> {
    let mut out: Vec<Event> = s
        .models
        .iter()
        .flat_map(|m| {
            m.value.events.iter().filter(|e| e.published).map(|e| Event {
                context: m.value.context.clone(),
                name: e.name.clone(),
                version: i64::from(e.version),
                fields: e.fields.iter().map(|f| (f.name.clone(), f.r#type.clone())).collect(),
            })
        })
        .collect();
    out.sort();
    out
}

/// 公開の契約を JSON にする。同じ仕様なら同じ文字列になる（指紋で比べるため）。
pub fn render(s: &Spec) -> String {
    let system = s.context_map.as_ref().map(|c| c.value.name.clone()).unwrap_or_default();
    let evs = events(s)
        .into_iter()
        .map(|e| {
            Value::Obj(vec![
                ("context".into(), Value::str(e.context)),
                ("name".into(), Value::str(e.name)),
                ("version".into(), Value::Int(e.version)),
                (
                    "fields".into(),
                    Value::Arr(e.fields.into_iter().map(|(n, t)| Value::Obj(vec![("name".into(), Value::str(n)), ("type".into(), Value::str(t))])).collect()),
                ),
            ])
        })
        .collect();
    gojson::encode_indent(&Value::Obj(vec![("format".into(), Value::str(FORMAT)), ("system".into(), Value::str(system)), ("events".into(), Value::Arr(evs))]))
}

/// 写しが公開の契約の形なら、イベントを読む。違う形（OpenAPI など）なら None。
pub fn parse(bytes: &[u8]) -> Option<Vec<Event>> {
    let v = gojson::parse(std::str::from_utf8(bytes).ok()?).ok()?;
    if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return None;
    }
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let mut out = vec![];
    for e in v.get("events").and_then(Value::as_arr)? {
        out.push(Event {
            context: s(e, "context"),
            name: s(e, "name"),
            version: e.get("version").and_then(Value::as_f64).unwrap_or(0.0) as i64,
            fields: e.get("fields").and_then(Value::as_arr).map(|fs| fs.iter().map(|f| (s(f, "name"), s(f, "type"))).collect()).unwrap_or_default(),
        });
    }
    Some(out)
}

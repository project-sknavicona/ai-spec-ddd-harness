//! ほかの案件の公開の契約を読む。
//!
//! 複数の案件（リポジトリ）をまたぐとき、利用する側は、提供する側の `model.yaml` をそのまま
//! 外部のシステムの約束の写し（spec/external/）にする。提供する側は、仕様を直してコミットするだけでよい
//! （書き出しなどの追加の手順は要らない）。
//! 写しが model.yaml なら、公開するイベント（published: true）だけを取り出し、
//!   - ハッシュ値は、公開するイベントの部分だけから求める（公開しない集約などを直しても、写しが変わったとはしない）
//!   - EXTERNAL-PUBLISHED が、利用する側の uses と照合する

use crate::gojson::{self, Value};
use crate::spec::Model;
use crate::util::sha256_hex;
use crate::yaml::{self, FromNode};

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

/// 写しが sdh の model.yaml（format が sdh/model@…）なら、公開するイベントを読む（コンテキスト・名前の順）。
/// model.yaml でなければ None（OpenAPI など、ほかの形の写し）。
pub fn parse_model(bytes: &[u8]) -> Option<Vec<Event>> {
    let top = yaml::parse(std::str::from_utf8(bytes).ok()?).ok()??;
    if top.kind != yaml::Kind::Map || !top.get("format").is_some_and(|n| n.kind == yaml::Kind::Scalar && n.value.starts_with("sdh/model@")) {
        return None;
    }
    let m = Model::from_node(&top, &mut vec![]);
    let mut out: Vec<Event> = m
        .events
        .iter()
        .filter(|e| e.published)
        .map(|e| Event {
            context: m.context.clone(),
            name: e.name.clone(),
            version: i64::from(e.version),
            fields: e.fields.iter().map(|f| (f.name.clone(), f.r#type.clone())).collect(),
        })
        .collect();
    out.sort();
    Some(out)
}

/// 公開するイベントの部分のハッシュ値（sha256:<16 進>）。イベントを決まった形の JSON にしてから求める。
pub fn digest(events: &[Event]) -> String {
    let evs = events
        .iter()
        .map(|e| {
            Value::Obj(vec![
                ("context".into(), Value::str(&e.context)),
                ("name".into(), Value::str(&e.name)),
                ("version".into(), Value::Int(e.version)),
                (
                    "fields".into(),
                    Value::Arr(e.fields.iter().map(|(n, t)| Value::Obj(vec![("name".into(), Value::str(n)), ("type".into(), Value::str(t))])).collect()),
                ),
            ])
        })
        .collect();
    format!("sha256:{}", sha256_hex(gojson::encode_indent(&Value::Arr(evs)).as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = "format: sdh/model@1\ncontext: ordering\naggregates:\n  - name: Order\nevents:\n  - name: OrderConfirmed\n    version: 1\n    published: true\n    fields:\n      - { name: order_id, type: string }\n  - name: Internal\n";

    #[test]
    fn reads_only_published_events_of_a_model() {
        let evs = parse_model(MODEL.as_bytes()).unwrap();
        assert_eq!(evs, vec![Event { context: "ordering".into(), name: "OrderConfirmed".into(), version: 1, fields: vec![("order_id".into(), "string".into())] }]);
        assert_eq!(parse_model(b"openapi: 3.0.3\n"), None);
        assert_eq!(parse_model(b"{\"a\": 1}"), None);
    }

    #[test]
    fn digest_ignores_parts_that_are_not_published() {
        let base = digest(&parse_model(MODEL.as_bytes()).unwrap());
        // 公開しない集約・イベントを直しても、ハッシュ値は変わらない
        let internal = MODEL.replace("  - name: Order\n", "  - name: Order\n    states: [draft, done]\n").replace("  - name: Internal\n", "  - name: Internal2\n");
        assert_eq!(digest(&parse_model(internal.as_bytes()).unwrap()), base);
        // 公開するイベントの項目を変えれば、ハッシュ値が変わる
        let changed = MODEL.replace("order_id, type: string", "order_id, type: integer");
        assert_ne!(digest(&parse_model(changed.as_bytes()).unwrap()), base);
    }
}

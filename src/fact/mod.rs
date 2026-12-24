//! 観測事実の型と、仕様から観測事実を作る処理（03 の「観測事実」）。

pub mod fromspec;
pub use fromspec::from_spec;

use crate::gojson::{self, ToJson, Value};
use crate::util::sha256_hex;

// 出どころ。
pub const ORIGIN_SPEC: &str = "spec";
pub const ORIGIN_TELESCOPE: &str = "telescope";
pub const ORIGIN_VISUAL: &str = "visual";

/// 観測事実。5 つの項目（種類・観点・主語・述語・内容）を持つ。
#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    pub id: String,
    pub kind: String,
    pub axis: String,
    pub subject: String,
    pub predicate: String,
    pub content: Content,
}

/// 値と証拠。
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    pub value: Value,
    pub evidence: Evidence,
}

/// 証拠。必須。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Evidence {
    pub origin: String,
    pub source: String,
    /// 空なら JSON に出さない。
    pub digest: String,
    pub observer: String,
}

impl ToJson for Evidence {
    fn to_json(&self) -> Value {
        let mut kv = vec![("origin".into(), Value::str(&self.origin)), ("source".into(), Value::str(&self.source))];
        if !self.digest.is_empty() {
            kv.push(("digest".into(), Value::str(&self.digest)));
        }
        kv.push(("observer".into(), Value::str(&self.observer)));
        Value::Obj(kv)
    }
}

impl ToJson for Fact {
    fn to_json(&self) -> Value {
        Value::Obj(vec![
            ("id".into(), Value::str(&self.id)),
            ("kind".into(), Value::str(&self.kind)),
            ("axis".into(), Value::str(&self.axis)),
            ("subject".into(), Value::str(&self.subject)),
            ("predicate".into(), Value::str(&self.predicate)),
            (
                "content".into(),
                Value::Obj(vec![("value".into(), self.content.value.clone()), ("evidence".into(), self.content.evidence.to_json())]),
            ),
        ])
    }
}

impl Fact {
    /// 観測事実を作り、ID を計算する。
    /// ID は、出どころ・種類・軸・主語・述語・値から計算する。証拠の位置は含めないので、行が動いても ID は変わらない。
    pub fn new(kind: &str, axis: &str, subject: &str, predicate: &str, value: Value, ev: Evidence) -> Fact {
        let mut f = Fact {
            id: String::new(),
            kind: kind.into(),
            axis: axis.into(),
            subject: subject.into(),
            predicate: predicate.into(),
            content: Content { value, evidence: ev },
        };
        f.id = compute_id(&f);
        f
    }

    /// 値のオブジェクトから文字列の項目を引く。
    pub fn str_value(&self, key: &str) -> &str {
        self.content.value.get(key).and_then(Value::as_str).unwrap_or("")
    }
}

fn compute_id(f: &Fact) -> String {
    // Go の encoding/json と同じく、map のキーを並べ替えて出すので、同じ値なら同じバイト列になる。
    let v = Value::Arr(vec![
        Value::str(&f.content.evidence.origin),
        Value::str(&f.kind),
        Value::str(&f.axis),
        Value::str(&f.subject),
        Value::str(&f.predicate),
        f.content.value.clone(),
    ]);
    let h = sha256_hex(gojson::marshal(&v).as_bytes());
    format!("F-{}", &h[..16])
}

/// 観測事実を決まった順に並べる（同じ入力なら同じ出力にするため）。
pub fn sort(fs: &mut [Fact]) {
    fs.sort_by(|a, b| {
        a.kind.cmp(&b.kind).then_with(|| a.subject.cmp(&b.subject)).then_with(|| a.predicate.cmp(&b.predicate)).then_with(|| a.id.cmp(&b.id))
    });
}

/// 文字列の値のマップ（Go の map[string]any に当たる。キーの順に並ぶ）。
#[macro_export]
macro_rules! vmap {
    ($($k:expr => $v:expr),* $(,)?) => {
        $crate::gojson::Value::map(vec![$(($k.to_string(), $crate::gojson::ToJson::to_json(&$v))),*])
    };
}

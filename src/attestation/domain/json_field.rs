//! 受領証と go test -json の、項目の探し方。

use crate::foundation::domain::json::JsonValue;

/// オブジェクトの項目。大文字と小文字の違いは無視し、同じ名前が 2 つあれば後のものを返す（0.9.19 と同じ）。
pub fn field<'a>(value: &'a JsonValue, name: &str) -> Option<&'a JsonValue> {
    match value {
        JsonValue::Object(items) => items.iter().rev().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, v)| v),
        _ => None,
    }
}

//! 未観測：検査していない、検査できなかった、または、判定をまだ決めないこと。

use crate::foundation::domain::json::{JsonValue, ToJson};

/// 未観測 1 件。安全とも違反とも判定せず、理由と一緒に出す（POL-0301-NEVER-SILENT）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unobserved {
    /// 検査していないか、判定をまだ決めないもの
    pub what: String,
    pub reason: String,
}

impl Unobserved {
    pub fn new(what: impl Into<String>, reason: impl Into<String>) -> Unobserved {
        Unobserved { what: what.into(), reason: reason.into() }
    }
}

impl ToJson for Unobserved {
    fn to_json(&self) -> JsonValue {
        JsonValue::object([("what", JsonValue::str(&self.what)), ("reason", JsonValue::str(&self.reason))])
    }
}

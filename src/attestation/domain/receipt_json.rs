//! 受領証の JSON（sdh/attest@1）。項目の順と字下げは、0.9.19 が書いたものと同じにする。

use std::collections::BTreeMap;

use super::acceptance_id::AcceptanceId;
use super::coverage::Coverage;
use super::json_field::field;
use super::lint::Lint;
use super::outcome::{AcceptanceResult, TestOutcome};
use super::receipt::Receipt;
use crate::foundation::domain::json::{JsonValue, ToJson, pretty_escaped};
use crate::foundation::domain::json_read;

/// ファイルに書く文字列。空の項目のうち reports から後のものは書かない。
pub fn write(receipt: &Receipt) -> String {
    let r = receipt;
    let mut items = vec![
        ("format", JsonValue::str(&r.format)),
        ("commit", JsonValue::str(&r.commit)),
        ("dirty", JsonValue::Bool(r.dirty)),
        ("command", JsonValue::strs(&r.command)),
        ("exit_code", r.exit_code.to_json()),
        ("at", JsonValue::str(&r.at)),
        ("tool_version", JsonValue::str(&r.tool_version)),
        ("reader", JsonValue::str(&r.reader)),
        ("results", JsonValue::object(r.results.iter().map(|(id, result)| (id.as_str(), JsonValue::str(result.name()))))),
        ("tests", JsonValue::object(r.tests.iter().map(|(test, outcome)| (test.as_str(), JsonValue::str(outcome.name()))))),
    ];
    let optional = [
        ("reports", (!r.reports.is_empty()).then(|| JsonValue::strs(&r.reports))),
        ("env", (!r.env.is_empty()).then(|| JsonValue::str(&r.env))),
        ("evidence", (!r.evidence.is_empty()).then(|| r.evidence.to_json())),
        ("sources", (!r.sources.is_empty()).then(|| r.sources.to_json())),
        ("links", (!r.links.is_empty()).then(|| JsonValue::object(r.links.iter().map(|(id, tests)| (id.as_str(), JsonValue::strs(tests)))))),
        ("coverage", r.coverage.as_ref().map(Coverage::to_json)),
        ("lint", r.lint.as_ref().map(Lint::to_json)),
    ];
    items.extend(optional.into_iter().filter_map(|(key, value)| Some((key, value?))));
    pretty_escaped(&JsonValue::object(items)) + "\n"
}

/// ファイルの中身から読む。無い項目は空とし、型の違う項目があれば Err を返す。
pub fn read(text: &str) -> Result<Receipt, String> {
    let read = || -> Result<Receipt, String> {
        let value = json_read::parse(text)?;
        if !matches!(value, JsonValue::Object(_) | JsonValue::Null) {
            return Err("オブジェクトではありません".into());
        }
        decode(&Fields(&value))
    };
    read().map_err(|e| format!("受領証を読めません: {e}"))
}

fn decode(f: &Fields) -> Result<Receipt, String> {
    Ok(Receipt {
        format: f.text("format")?,
        commit: f.text("commit")?,
        dirty: f.get("dirty", false, |v| if let JsonValue::Bool(b) = v { Some(*b) } else { None })?,
        command: f.texts("command")?,
        exit_code: f.get("exit_code", 0, |v| if let JsonValue::Int(i) = v { i32::try_from(*i).ok() } else { None })?,
        at: f.text("at")?,
        tool_version: f.text("tool_version")?,
        reader: f.text("reader")?,
        results: f.map("results", AcceptanceId::new, |v| v.as_str().map(AcceptanceResult::from_name))?,
        tests: f.map("tests", str::to_string, |v| v.as_str().map(TestOutcome::from_name))?,
        reports: f.texts("reports")?,
        env: f.text("env")?,
        evidence: f.map("evidence", str::to_string, string)?,
        sources: f.map("sources", str::to_string, string)?,
        links: f.map("links", AcceptanceId::new, strings)?,
        coverage: field(f.0, "coverage").and_then(Coverage::from_json),
        lint: field(f.0, "lint").and_then(Lint::from_json),
    })
}

/// 受領証の項目を、型を確かめて取り出す。
struct Fields<'a>(&'a JsonValue);

impl Fields<'_> {
    /// 項目を convert で読む。無いか null なら empty、convert が None なら誤り。
    fn get<T>(&self, name: &str, empty: T, convert: impl Fn(&JsonValue) -> Option<T>) -> Result<T, String> {
        match field(self.0, name) {
            None | Some(JsonValue::Null) => Ok(empty),
            Some(value) => convert(value).ok_or_else(|| format!("{name} の型が違います")),
        }
    }

    fn text(&self, name: &str) -> Result<String, String> {
        self.get(name, String::new(), string)
    }

    fn texts(&self, name: &str) -> Result<Vec<String>, String> {
        self.get(name, vec![], strings)
    }

    fn map<K: Ord, V>(
        &self,
        name: &str,
        key: impl Fn(&str) -> K,
        value: impl Fn(&JsonValue) -> Option<V>,
    ) -> Result<BTreeMap<K, V>, String> {
        self.get(name, BTreeMap::new(), |v| match v {
            JsonValue::Object(items) => items.iter().map(|(k, v)| Some((key(k), value(v)?))).collect(),
            _ => None,
        })
    }
}

fn string(value: &JsonValue) -> Option<String> {
    value.as_str().map(str::to_string)
}

fn strings(value: &JsonValue) -> Option<Vec<String>> {
    value.as_array()?.iter().map(string).collect()
}

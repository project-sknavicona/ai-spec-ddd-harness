//! 環境の記録の JSON（sdh/environment@1）。
//! 読めない記録を空とみなすと、前に崩れていると分かった結果が消えるので、形が違えば理由を付けて Err を返す。

use std::collections::BTreeSet;

use super::environment_record::{EnvironmentRecord, FORMAT, RecordedContract, RecordedResult};
use super::outcome::TestOutcome;
use crate::foundation::domain::date::parse_rfc3339;
use crate::foundation::domain::json::{JsonValue, pretty};
use crate::foundation::domain::json_read;
use crate::specification::domain::environment::{BY_MANUAL, BY_TEST, BY_VERSION};
use crate::specification::domain::identifier::number_part;

/// ファイルに書く文字列。環境契約は ID の順、結果は手段・ファイル・テストの名前の順に並べる。
pub fn write(record: &EnvironmentRecord) -> String {
    let mut contracts: Vec<&RecordedContract> = record.contracts.iter().collect();
    contracts.sort_by(|a, b| a.id.cmp(&b.id));
    pretty(&JsonValue::object([
        ("format", JsonValue::str(FORMAT)),
        ("environment", JsonValue::str(&record.environment)),
        ("contracts", JsonValue::Array(contracts.into_iter().map(contract_json).collect())),
    ]))
}

fn contract_json(contract: &RecordedContract) -> JsonValue {
    let mut results: Vec<&RecordedResult> = contract.results.iter().collect();
    results.sort_by_key(|r| (&r.method, &r.file, &r.test));
    JsonValue::object([
        ("id", JsonValue::str(&contract.id)),
        ("statement", JsonValue::str(&contract.statement)),
        ("version", JsonValue::str(&contract.version)),
        ("results", JsonValue::Array(results.into_iter().map(result_json).collect())),
    ])
}

fn result_json(result: &RecordedResult) -> JsonValue {
    let mut items = vec![("method", JsonValue::str(&result.method))];
    if result.method == BY_TEST {
        items.extend([("test", JsonValue::str(&result.test)), ("file", JsonValue::str(&result.file))]);
    }
    items.extend(result.outcome.iter().map(|outcome| ("outcome", JsonValue::str(outcome.name()))));
    items.extend([("at", JsonValue::str(&result.at)), ("commit", JsonValue::str(&result.commit))]);
    JsonValue::object(items)
}

/// 環境 environment の記録として読む。
pub fn read(text: &str, environment: &str) -> Result<EnvironmentRecord, String> {
    let value = json_read::parse(text)?;
    let format = text_of(&value, "format")?;
    if format != FORMAT {
        return Err(format!("format が {FORMAT} ではありません（{format:?}）"));
    }
    let written = text_of(&value, "environment")?;
    if written != environment {
        return Err(format!("environment が、ファイルの名前と違います（{written:?}）"));
    }
    let contracts: Vec<RecordedContract> = list_of(&value, "contracts")?.iter().map(read_contract).collect::<Result<_, _>>()?;
    // git のマージの競合で両方を残すと起きる。片方だけを使うと、もう片方の fail を見落とす
    let mut numbers = BTreeSet::new();
    if let Some(twice) = contracts.iter().find(|c| !numbers.insert(number_part(&c.id))) {
        return Err(format!("環境契約 {} が 2 件以上あります", number_part(&twice.id)));
    }
    Ok(EnvironmentRecord { environment: written, contracts })
}

fn read_contract(value: &JsonValue) -> Result<RecordedContract, String> {
    let id = text_of(value, "id")?;
    let results = list_of(value, "results")?.iter().map(read_result).collect::<Result<_, _>>();
    let results = results.map_err(|e: String| format!("{id} の {e}"))?;
    Ok(RecordedContract { statement: text_of(value, "statement")?, version: optional_text(value, "version")?, results, id })
}

fn read_result(value: &JsonValue) -> Result<RecordedResult, String> {
    let method = text_of(value, "method")?;
    let outcome = match (method.as_str(), optional_text(value, "outcome")?.as_str()) {
        (BY_VERSION, "") => None,
        (BY_TEST | BY_MANUAL, "pass") => Some(TestOutcome::Pass),
        (BY_TEST | BY_MANUAL, "fail") => Some(TestOutcome::Fail),
        (_, outcome) => return Err(format!("method {method:?} と outcome {outcome:?} の組は使えません")),
    };
    let at = text_of(value, "at")?;
    if parse_rfc3339(&at).is_none() {
        return Err(format!("at {at:?} が日時ではありません"));
    }
    let (test, file) = if method == BY_TEST { (text_of(value, "test")?, text_of(value, "file")?) } else { Default::default() };
    Ok(RecordedResult { method, test, file, outcome, at, commit: optional_text(value, "commit")? })
}

fn text_of(value: &JsonValue, key: &str) -> Result<String, String> {
    value.get(key).and_then(JsonValue::as_str).map(str::to_string).ok_or_else(|| format!("{key} がありません"))
}

fn optional_text(value: &JsonValue, key: &str) -> Result<String, String> {
    if value.get(key).is_some() { text_of(value, key).map_err(|_| format!("{key} が文字列ではありません")) } else { Ok(String::new()) }
}

fn list_of<'a>(value: &'a JsonValue, key: &str) -> Result<&'a [JsonValue], String> {
    value.get(key).and_then(JsonValue::as_array).ok_or_else(|| format!("{key} がありません"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_result_makes_the_record_unreadable() {
        let record = |result: &str| {
            let text = format!(
                r#"{{"format":"{FORMAT}","environment":"linux","contracts":[{{"id":"E","statement":"s","results":[{{{result}}}]}}]}}"#
            );
            read(&text, "linux")
        };
        let at = r#""at":"2026-01-01T00:00:00Z""#;
        assert!(record(&format!(r#""method":"manual","outcome":"pass",{at}"#)).is_ok());
        assert!(record(&format!(r#""method":"version",{at}"#)).is_ok());
        for bad in [
            format!(r#""method":"manual","outcome":"ok",{at}"#),
            format!(r#""method":"manual",{at}"#),
            format!(r#""method":"test","outcome":"pass",{at}"#),
            r#""method":"manual","outcome":"pass","at":"2026-01-01""#.to_string(),
        ] {
            assert!(record(&bad).is_err(), "{bad}");
        }
    }
}

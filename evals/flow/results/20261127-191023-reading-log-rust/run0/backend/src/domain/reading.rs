//! 読んだ記録・学んだことの規則（INV-0006・INV-0007・INV-0008・INV-0010・INV-0012）。

use serde_json::Value;

use super::date::CalendarDate;

pub const MAX_NOTE_CHARS: usize = 10_000;

pub const IN_PROGRESS_MESSAGE: &str = "読書中の記録があるため、読み終えた日の無い記録は追加できません";
pub const ALREADY_FINISHED_MESSAGE: &str = "すでに読み終えた記録です";
const ORDER_MESSAGE: &str = "読み終えた日は読み始めた日以後の日付で入力してください";

#[derive(Debug)]
pub struct NewReading {
    pub started: CalendarDate,
    pub finished: Option<CalendarDate>,
}

/// 日付の項目を取り出す。無い（null）なら None。正しくない・範囲外なら理由を返す。
fn date_field(body: &Value, key: &str, label: &str, today: CalendarDate) -> Result<Option<CalendarDate>, String> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_str()
            .and_then(CalendarDate::parse)
            .filter(|d| d.is_recordable(today))
            .map(Some)
            .ok_or_else(|| format!("{label}は 1000-01-01 から今日までの日付で入力してください")),
    }
}

/// 読んだ記録の入力を検査する（読書中の重複は、本の状態が要るので別に判定する）。
pub fn parse_new_reading(body: &Value, today: CalendarDate) -> Result<NewReading, String> {
    let started = date_field(body, "started", "読み始めた日", today)?
        .ok_or_else(|| "読み始めた日を入力してください".to_string())?;
    let finished = date_field(body, "finished", "読み終えた日", today)?;
    if let Some(f) = finished {
        if f < started {
            return Err(ORDER_MESSAGE.to_string());
        }
    }
    Ok(NewReading { started, finished })
}

/// 読み終えた日を入れる入力を検査する（すでに読み終えているかは、記録の状態が要るので別に判定する）。
pub fn parse_finish(body: &Value, started: CalendarDate, today: CalendarDate) -> Result<CalendarDate, String> {
    let has_other_field = body.as_object().map(|o| o.keys().any(|k| k != "finished")).unwrap_or(false);
    if has_other_field {
        return Err("読み終えた日以外は変えられません".to_string());
    }
    let finished = date_field(body, "finished", "読み終えた日", today)?
        .ok_or_else(|| "読み終えた日を入力してください".to_string())?;
    if finished < started {
        return Err(ORDER_MESSAGE.to_string());
    }
    Ok(finished)
}

/// 学んだことの文章を検査し、前後の空白を除いて返す。
pub fn parse_note(body: &Value) -> Result<String, String> {
    let text = body.get("text").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    if text.is_empty() {
        return Err("学んだことを入力してください".to_string());
    }
    if text.chars().count() > MAX_NOTE_CHARS {
        return Err("学んだことは 10000 字までで入力してください".to_string());
    }
    Ok(text.to_string())
}

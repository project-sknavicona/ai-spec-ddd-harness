//! 買った記録の規則（INV-0004・INV-0005・INV-0012）。

use serde_json::Value;

use super::date::CalendarDate;
use super::price::Price;

pub const MAX_PLACE_CHARS: usize = 200;

#[derive(Debug)]
pub struct NewPurchase {
    pub date: CalendarDate,
    pub place: Option<String>,
    pub price: Price,
}

pub const DATE_RANGE_MESSAGE: &str = "買った日は 1000-01-01 から今日までの日付で入力してください";

/// 入力（JSON の本文）を検査し、記録できる形にする。誤りは日本語の理由を返す。
pub fn parse_new_purchase(body: &Value, today: CalendarDate) -> Result<NewPurchase, String> {
    let date = match body.get("date") {
        None | Some(Value::Null) => return Err("買った日を入力してください".to_string()),
        Some(v) => v
            .as_str()
            .and_then(CalendarDate::parse)
            .filter(|d| d.is_recordable(today))
            .ok_or_else(|| DATE_RANGE_MESSAGE.to_string())?,
    };
    let price = match body.get("price") {
        Some(v) if v.as_i64().is_some() => Price::new(v.as_i64().unwrap()).map_err(|m| m.to_string())?,
        // i64 を超える正の整数は、1 億円を超えている
        Some(v) if v.is_u64() => return Err("価格は 1 億円以下で入力してください".to_string()),
        _ => return Err("価格は 0 円以上の整数で入力してください".to_string()),
    };
    let place = match body.get("place") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let t = v.as_str().ok_or_else(|| "場所は文字で入力してください".to_string())?.trim();
            if t.chars().count() > MAX_PLACE_CHARS {
                return Err("場所は 200 字までで入力してください".to_string());
            }
            if t.is_empty() { None } else { Some(t.to_string()) }
        }
    };
    Ok(NewPurchase { date, place, price })
}

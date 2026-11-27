//! 買った記録（Book の中身）：買った日・場所（省略できる）・価格（INV-0002）。

use crate::date::Date;
use crate::price::Price;

#[derive(Debug, PartialEq)]
pub struct Purchase {
    pub date: Date,
    pub place: Option<String>,
    pub price: Price,
}

/// 入力を検査する。価格は、JSON の整数として読めたもの（None は無い・整数でない）。
pub fn validate_purchase(
    date: Option<&str>,
    place: Option<&str>,
    price: Option<i64>,
) -> Result<Purchase, String> {
    let date = Date::parse(date.unwrap_or(""), "買った日")?;
    let price = match price {
        Some(yen) => Price::new(yen)?,
        None => return Err("価格は、0 円以上の整数で入力してください".to_string()),
    };
    let place = place.map(str::trim).filter(|p| !p.is_empty()).map(str::to_string);
    Ok(Purchase { date, place, price })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_and_price_are_required_and_place_is_optional() {
        assert!(validate_purchase(None, None, Some(100)).is_err());
        assert!(validate_purchase(Some("2026-03-05"), None, None).is_err());
        assert!(validate_purchase(Some("2026-03-05"), None, Some(-1)).is_err());
        let p = validate_purchase(Some("2026-03-05"), Some(" "), Some(0)).unwrap();
        assert_eq!(p.place, None);
        assert_eq!(p.price.yen(), 0);
    }
}

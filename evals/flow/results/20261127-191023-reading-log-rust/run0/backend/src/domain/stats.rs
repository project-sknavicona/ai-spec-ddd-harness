//! 年ごとの集計の規則（POL-0001・POL-0002・POL-0003）。
//!
//! 数え方：使ったお金は買った日がその年の買った記録の価格の合計、読み終えた回数は読み終えた日がその年の
//! 読んだ記録の件数、読み終えた本の数はその年に読み終えた記録のある本の数（同じ本は 1 冊）。読書中は数えない。

use std::collections::HashSet;

use super::date::CalendarDate;

pub const YEAR_MESSAGE: &str = "年は 1000 から 9999 の整数で入力してください";

/// 問い合わせの文字列（"year=2026" など）から年を取り出す。
/// 年は 4 桁の数字だけを受け付ける（先頭の 0・符号・小数・URL の符号化は受け付けない）。
pub fn parse_year(query: Option<&str>) -> Result<i32, String> {
    let value = query
        .unwrap_or("")
        .split('&')
        .find_map(|pair| pair.strip_prefix("year="))
        .unwrap_or("");
    if value.len() != 4 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(YEAR_MESSAGE.to_string());
    }
    match value.parse::<i32>() {
        Ok(y) if (1000..=9999).contains(&y) => Ok(y),
        _ => Err(YEAR_MESSAGE.to_string()),
    }
}

/// 買った記録のうち、集計に要る事実
pub struct PurchaseFact {
    pub date: CalendarDate,
    pub price: i64,
}

/// 読んだ記録のうち、集計に要る事実（読み終えた日が空なら読書中）
pub struct ReadingFact {
    pub book_id: i64,
    pub finished: Option<CalendarDate>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct YearlyStats {
    pub year: i32,
    pub books_finished: i64,
    pub readings_finished: i64,
    pub spent: i64,
}

pub fn yearly(year: i32, purchases: &[PurchaseFact], readings: &[ReadingFact]) -> YearlyStats {
    let in_year = |d: &CalendarDate| d.year() as i32 == year;
    let spent = purchases.iter().filter(|p| in_year(&p.date)).map(|p| p.price).sum();
    let finished: Vec<&ReadingFact> = readings
        .iter()
        .filter(|r| r.finished.as_ref().map(in_year).unwrap_or(false))
        .collect();
    let books: HashSet<i64> = finished.iter().map(|r| r.book_id).collect();
    YearlyStats {
        year,
        books_finished: books.len() as i64,
        readings_finished: finished.len() as i64,
        spent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> CalendarDate {
        CalendarDate::parse(s).unwrap()
    }

    // AC-0004-03 AC-0004-04 AC-0004-05（数え方）
    #[test]
    fn ac_0004_03_04_05_counting_rules() {
        let readings = [
            ReadingFact { book_id: 1, finished: Some(d("2026-02-20")) },
            ReadingFact { book_id: 1, finished: Some(d("2026-09-01")) },
            ReadingFact { book_id: 2, finished: None },
            ReadingFact { book_id: 3, finished: Some(d("2026-01-05")) },
        ];
        let s = yearly(2026, &[], &readings);
        assert_eq!((s.readings_finished, s.books_finished), (3, 2));
        let s = yearly(2025, &[], &readings);
        assert_eq!((s.readings_finished, s.books_finished), (0, 0));
    }

    // AC-0004-03（ISBN の無い本を重複して登録した場合は、別の本として数える）
    #[test]
    fn ac_0004_03_duplicate_books_without_isbn_count_separately() {
        let readings = [
            ReadingFact { book_id: 1, finished: Some(d("2026-02-20")) },
            ReadingFact { book_id: 2, finished: Some(d("2026-02-21")) },
        ];
        assert_eq!(yearly(2026, &[], &readings).books_finished, 2);
    }

    // AC-0004-01（買った日で年を決める）
    #[test]
    fn ac_0004_01_spent_by_purchase_date() {
        let purchases = [
            PurchaseFact { date: d("2026-01-01"), price: 1500 },
            PurchaseFact { date: d("2026-12-31"), price: 800 },
            PurchaseFact { date: d("2025-12-31"), price: 300 },
        ];
        assert_eq!(yearly(2026, &purchases, &[]).spent, 2300);
        assert_eq!(yearly(2025, &purchases, &[]).spent, 300);
    }

    // AC-0004-07（年は 4 桁の数字だけ）
    #[test]
    fn ac_0004_07_year_must_be_four_digits() {
        assert_eq!(parse_year(Some("year=2026")), Ok(2026));
        for q in ["year=02026", "year=+2026", "year=%32026", "year=2026.0", "year= 2026", "year=999", "year=10000"] {
            assert!(parse_year(Some(q)).is_err(), "{q}");
        }
    }
}

//! 読書記録コンテキストの型（model.yaml の集約・値オブジェクトに当たる）。
use crate::isbn;
use serde_json::{json, Value};

/// ISBN（値オブジェクト）。13 桁にそろえた形だけを持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Isbn(String);

impl Isbn {
    pub fn parse(input: &str) -> Result<Isbn, String> {
        isbn::normalize(input).map(Isbn)
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 金額（値オブジェクト）。円の整数で、0 円以上（INV-0005）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money(i64);

impl Money {
    pub fn yen(v: i64) -> Result<Money, String> {
        if v < 0 {
            return Err("価格は 0 円以上でなければなりません".into());
        }
        Ok(Money(v))
    }
    pub fn value(&self) -> i64 {
        self.0
    }
}

/// 本（集約ルート）。題名・著者は空白だけでなく、ISBN は省略できる。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub isbn: Option<Isbn>,
}

impl Book {
    /// 登録前の本を作る（id は保存のあとに付く）。
    pub fn new(title: &str, author: &str, isbn: Option<Isbn>) -> Result<Book, String> {
        if title.trim().is_empty() || author.trim().is_empty() {
            return Err("題名と著者は必須です".into());
        }
        Ok(Book { id: 0, title: title.to_string(), author: author.to_string(), isbn })
    }

    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "title": self.title, "author": self.author,
                "isbn": self.isbn.as_ref().map(|i| i.as_str()) })
    }
}

/// 買った記録（Book の内側）。日付は実在する "YYYY-MM-DD"、場所は空白だけでなく、価格は Money。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Purchase {
    pub id: i64,
    pub book_id: i64,
    pub date: String,
    pub place: String,
    pub price: Money,
}

impl Purchase {
    pub fn new(book_id: i64, date: &str, place: &str, price: i64) -> Result<Purchase, String> {
        if !crate::date::is_valid(date) {
            return Err("日付が正しくありません".into());
        }
        if place.trim().is_empty() {
            return Err("場所は必須です".into());
        }
        Ok(Purchase { id: 0, book_id, date: date.to_string(), place: place.to_string(), price: Money::yen(price)? })
    }

    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "book_id": self.book_id, "date": self.date,
                "place": self.place, "price": self.price.value() })
    }
}

/// 読んだ記録（Book の内側）。読了日が無ければ読書中。読了日は読み始めた日と同じ日かそれより後（INV-0006）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub id: i64,
    pub book_id: i64,
    pub started: String,
    pub finished: Option<String>,
}

impl Reading {
    pub fn new(book_id: i64, started: &str, finished: Option<&str>) -> Result<Reading, String> {
        if !crate::date::is_valid(started) {
            return Err("読み始めた日が正しくありません".into());
        }
        if let Some(f) = finished {
            if !crate::date::is_valid(f) {
                return Err("読み終えた日が正しくありません".into());
            }
            // "YYYY-MM-DD" は文字列の順が日付の順と一致する
            if f < started {
                return Err("読み終えた日は読み始めた日以後でなければなりません".into());
            }
        }
        Ok(Reading { id: 0, book_id, started: started.to_string(), finished: finished.map(|s| s.to_string()) })
    }

    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "book_id": self.book_id, "started": self.started, "finished": self.finished })
    }
}

/// 学んだこと（読んだ記録に属する）。文章は空白だけでなく、読書中でも読了済みでも足せる（INV-0003）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub id: i64,
    pub reading_id: i64,
    pub text: String,
}

impl Note {
    pub fn new(reading_id: i64, text: &str) -> Result<Note, String> {
        if text.trim().is_empty() {
            return Err("学んだことの文章は必須です".into());
        }
        Ok(Note { id: 0, reading_id, text: text.to_string() })
    }

    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "reading_id": self.reading_id, "text": self.text })
    }
}

/// 年ごとの集計（読み取り用の値。集約ではない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearlySummary {
    pub year: i64,
    pub books_finished: i64,
    pub readings_finished: i64,
    pub spent: Money,
}

impl YearlySummary {
    /// 年の文字列は、1〜9999 の整数（数字だけ）でなければならない。
    pub fn parse_year(s: &str) -> Result<i64, String> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) || s.len() > 4 {
            return Err("year は 1〜9999 の整数で指定してください".into());
        }
        match s.parse::<i64>() {
            Ok(y) if (1..=9999).contains(&y) => Ok(y),
            _ => Err("year は 1〜9999 の整数で指定してください".into()),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({ "year": self.year, "books_finished": self.books_finished,
                "readings_finished": self.readings_finished, "spent": self.spent.value() })
    }
}

//! 読書記録の言葉（spec/contexts/readinglog/model.yaml）：集約 Book と、値オブジェクト Isbn・Price・Date。
use crate::isbn;

/// 集約の根。題名と著者は空でなく、ISBN は省略できる。
#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub isbn: Option<Isbn>,
}

impl Book {
    /// 題名と著者の前後の空白を除き、空なら日本語の説明を返す。
    pub fn new_checked(title: &str, author: &str, isbn: Option<Isbn>) -> Result<Book, String> {
        let title = title.trim();
        let author = author.trim();
        if title.is_empty() {
            return Err("題名を入れてください".to_string());
        }
        if author.is_empty() {
            return Err("著者を入れてください".to_string());
        }
        Ok(Book { id: 0, title: title.to_string(), author: author.to_string(), isbn })
    }
}

/// 13 桁にそろえた、検査用の数字の合う ISBN。
#[derive(Debug, Clone, PartialEq)]
pub struct Isbn(String);

impl Isbn {
    pub fn parse(input: &str) -> Result<Isbn, String> {
        isbn::normalize(input).map(Isbn)
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 円の整数。0 以上（0 円を許す）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Price(i64);

impl Price {
    pub fn new(yen: i64) -> Result<Price, String> {
        if yen >= 0 {
            Ok(Price(yen))
        } else {
            Err("価格は 0 円以上の整数で入れてください".to_string())
        }
    }
    pub fn yen(&self) -> i64 {
        self.0
    }
}

/// 実在する日（YYYY-MM-DD）。時刻・タイムゾーンは持たない。
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Date(String);

impl Date {
    pub fn parse(s: &str) -> Result<Date, String> {
        let bad = || "日付は実在する日を YYYY-MM-DD で入れてください".to_string();
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return Err(bad());
        }
        let digits_ok = b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
        if !digits_ok {
            return Err(bad());
        }
        let (y, m, d): (u32, u32, u32) = (s[0..4].parse().unwrap(), s[5..7].parse().unwrap(), s[8..10].parse().unwrap());
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let days = match m {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => if leap { 29 } else { 28 },
            _ => return Err(bad()),
        };
        if y == 0 || d == 0 || d > days {
            return Err(bad());
        }
        Ok(Date(s.to_string()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

//! 読書記録コンテキストの業務の決まり。他の層に依存しない。

/// 本。
#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub isbn: Option<String>,
}

/// 登録する本（検査済み）。
#[derive(Debug, Clone, PartialEq)]
pub struct NewBook {
    pub title: String,
    pub author: String,
    pub isbn: Option<String>,
}

/// 買った記録。
#[derive(Debug, Clone, PartialEq)]
pub struct Purchase {
    pub id: i64,
    pub book_id: i64,
    pub date: String,
    pub place: String,
    pub price: i64,
}

/// 記録する買った記録（検査済み）。
#[derive(Debug, Clone, PartialEq)]
pub struct NewPurchase {
    pub date: Day,
    pub place: String,
    pub price: Price,
}

/// 記録する読んだ記録（検査済み）。
#[derive(Debug, Clone, PartialEq)]
pub struct NewReading {
    pub started: Day,
    pub finished: Option<Day>,
}

/// 読み終えた日を入れられない理由。
#[derive(Debug, Clone, PartialEq)]
pub enum FinishError {
    /// すでに読み終えた日がある（INV-0009）。
    AlreadyFinished,
    /// 読み始めた日より前（INV-0002）。
    BeforeStarted,
}

/// 学んだこと。
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub id: i64,
    pub reading_id: i64,
    pub text: String,
}

/// 読んだ記録（学んだことを持つ）。
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub id: i64,
    pub book_id: i64,
    pub started: String,
    pub finished: Option<String>,
    pub notes: Vec<Note>,
}

/// 前後の空白を除いて、空なら None。
fn non_blank(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

/// 本の登録の検査（INV-0010）。題名・著者は必須で空白だけは不可。isbn は省略できる。
/// 同じ題名・著者の重複は断らない（INV-0005）。
pub fn new_book(title: &str, author: &str, isbn: Option<&str>) -> Result<NewBook, String> {
    let title = non_blank(title).ok_or("題名が空です")?;
    let author = non_blank(author).ok_or("著者が空です")?;
    Ok(NewBook { title, author, isbn: isbn.map(|s| s.to_string()) })
}

/// 本の削除の可否（INV-0001）。買った記録か読んだ記録がある本は削除できない。
pub fn can_delete_book(purchases: usize, readings: usize) -> bool {
    purchases == 0 && readings == 0
}

/// 値段。日本円の整数で、0 以上（INV-0003）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Price(i64);

impl Price {
    pub fn new(yen: i64) -> Result<Price, String> {
        if yen < 0 {
            Err("値段は 0 以上です".to_string())
        } else {
            Ok(Price(yen))
        }
    }

    pub fn yen(&self) -> i64 {
        self.0
    }
}

/// 日付。時刻を持たない日単位で、"YYYY-MM-DD" の暦日（日本時間の暦で見る）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(String);

impl Day {
    pub fn parse(s: &str) -> Result<Day, String> {
        let bad = || format!("日付が正しくありません：{s}");
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return Err(bad());
        }
        let digits = |r: std::ops::Range<usize>| b[r].iter().all(|c| c.is_ascii_digit());
        if !(digits(0..4) && digits(5..7) && digits(8..10)) {
            return Err(bad());
        }
        let year: u32 = s[0..4].parse().map_err(|_| bad())?;
        let month: u32 = s[5..7].parse().map_err(|_| bad())?;
        let day: u32 = s[8..10].parse().map_err(|_| bad())?;
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let last = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return Err(bad()),
        };
        if day < 1 || day > last {
            return Err(bad());
        }
        Ok(Day(s.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 買った記録の検査（INV-0003・INV-0010）。date・place・price は必須。
/// date は正しい暦日、place は空白だけでなく、price は 0 以上の整数。
pub fn new_purchase(date: &str, place: &str, price: i64) -> Result<NewPurchase, String> {
    let date = Day::parse(date)?;
    let place = non_blank(place).ok_or("場所が空です")?;
    let price = Price::new(price)?;
    Ok(NewPurchase { date, place, price })
}

/// 読んだ記録の検査（INV-0002・INV-0010）。started は必須、finished は省略できる。
/// finished が started より前の記録は受け付けない（同じ日は受け付ける）。
pub fn new_reading(started: &str, finished: Option<&str>) -> Result<NewReading, String> {
    let started = Day::parse(started)?;
    let finished = match finished {
        Some(f) => Some(Day::parse(f)?),
        None => None,
    };
    if let Some(f) = &finished {
        if f < &started {
            return Err("読み終えた日が読み始めた日より前です".to_string());
        }
    }
    Ok(NewReading { started, finished })
}

/// 読書中の記録に読み終えた日を入れる（INV-0002・INV-0009）。
/// すでに読み終えている記録への上書きの拒否を、日付の前後の検査より先にする。
pub fn finish_reading(started: &str, current_finished: Option<&str>, finished: &Day) -> Result<(), FinishError> {
    if current_finished.is_some() {
        return Err(FinishError::AlreadyFinished);
    }
    if finished.as_str() < started {
        return Err(FinishError::BeforeStarted);
    }
    Ok(())
}

/// 学んだことの検査（INV-0004）。空や空白だけは不可。文章は書いたとおりに保存する。
pub fn new_note(text: &str) -> Result<String, String> {
    non_blank(text).ok_or("学んだことが空です")?;
    Ok(text.to_string())
}

/// 集計する年。日本時間の暦年（1/1〜12/31）。数字ちょうど 4 桁だけを受け付ける。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Year(u32);

impl Year {
    pub fn parse(s: &str) -> Result<Year, String> {
        if s.len() != 4 || !s.bytes().all(|c| c.is_ascii_digit()) {
            return Err(format!("年は数字 4 桁です：{s}"));
        }
        Ok(Year(s.parse().map_err(|_| "年が正しくありません".to_string())?))
    }

    pub fn number(&self) -> u32 {
        self.0
    }

    /// その年の最初の日と最後の日。
    pub fn first_and_last_day(&self) -> (String, String) {
        (format!("{:04}-01-01", self.0), format!("{:04}-12-31", self.0))
    }
}

/// 年ごとの集計（POL-0001〜0003）。
#[derive(Debug, Clone, PartialEq)]
pub struct YearlyStats {
    pub year: Year,
    pub books_finished: i64,
    pub readings_finished: i64,
    pub spent: i64,
}

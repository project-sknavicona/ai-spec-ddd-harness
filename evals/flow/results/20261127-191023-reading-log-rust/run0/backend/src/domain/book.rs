//! 本の登録の規則（INV-0001・INV-0002）。

use super::isbn::{self, Isbn};

pub const MAX_CHARS: usize = 200;

#[derive(Debug)]
pub struct NewBook {
    pub title: String,
    pub author: String,
    pub isbn: Option<Isbn>,
}

fn text(value: Option<&str>, empty_msg: &str, long_msg: &str) -> Result<String, String> {
    let t = value.unwrap_or("").trim();
    if t.is_empty() {
        return Err(empty_msg.to_string());
    }
    if t.chars().count() > MAX_CHARS {
        return Err(long_msg.to_string());
    }
    Ok(t.to_string())
}

/// 入力を検査し、保存できる形にする。誤りは日本語の理由を返す。
pub fn parse_new_book(
    title: Option<&str>,
    author: Option<&str>,
    isbn_raw: Option<&str>,
) -> Result<NewBook, String> {
    let title = text(title, "題名を入力してください", "題名は 200 字までで入力してください")?;
    let author = text(author, "著者を入力してください", "著者は 200 字までで入力してください")?;
    let isbn = match isbn_raw {
        None => None,
        Some(raw) => isbn::normalize(raw).map_err(|e| e.message().to_string())?,
    };
    Ok(NewBook { title, author, isbn })
}

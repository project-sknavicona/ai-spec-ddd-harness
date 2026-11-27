//! 本の登録の規則（INV-0001 と、題名・著者の必須）。

use crate::isbn::Isbn;

/// 本（集約のルート）。検査を通った、登録する本。
#[derive(Debug, PartialEq)]
pub struct Book {
    pub title: String,
    pub author: String,
    pub isbn: Option<Isbn>,
}

/// 入力を検査し、登録できる形にする。誤りは日本語の文で返す。
pub fn validate_new_book(
    title: Option<&str>,
    author: Option<&str>,
    isbn_input: Option<&str>,
) -> Result<Book, String> {
    let title = title.map(str::trim).unwrap_or("");
    if title.is_empty() {
        return Err("題名を入力してください".to_string());
    }
    let author = author.map(str::trim).unwrap_or("");
    if author.is_empty() {
        return Err("著者を入力してください".to_string());
    }
    let isbn = match isbn_input.map(str::trim) {
        None | Some("") => None,
        Some(s) => Some(Isbn::parse(s)?),
    };
    Ok(Book {
        title: title.to_string(),
        author: author.to_string(),
        isbn,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_title_or_author_is_rejected() {
        assert!(validate_new_book(Some(""), Some("a"), None).is_err());
        assert!(validate_new_book(Some("  "), Some("a"), None).is_err());
        assert!(validate_new_book(Some("t"), Some(" "), None).is_err());
        assert!(validate_new_book(None, Some("a"), None).is_err());
    }

    #[test]
    fn isbn_is_optional_and_normalized() {
        let b = validate_new_book(Some(" t "), Some("a"), Some("4-00-310101-4")).unwrap();
        assert_eq!(b.title, "t");
        assert_eq!(b.isbn.unwrap().as_str(), "9784003101018");
        assert_eq!(validate_new_book(Some("t"), Some("a"), None).unwrap().isbn, None);
    }
}

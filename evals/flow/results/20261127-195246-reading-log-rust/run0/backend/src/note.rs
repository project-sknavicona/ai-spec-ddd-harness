//! 学んだこと（読んだ記録の中身）：空でない文（INV-0007）。

/// 前後の空白を除いた文を返す。空は誤り。
pub fn validate_note(text: Option<&str>) -> Result<String, String> {
    let text = text.map(str::trim).unwrap_or("");
    if text.is_empty() {
        Err("学んだことを入力してください".to_string())
    } else {
        Ok(text.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_notes_are_rejected_and_text_is_trimmed() {
        assert!(validate_note(None).is_err());
        assert!(validate_note(Some("  ")).is_err());
        assert_eq!(validate_note(Some(" 学び ")).unwrap(), "学び");
    }
}

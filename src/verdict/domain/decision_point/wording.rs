//! 要判断事項の文を作る、小さな処理。

use crate::specification::domain::spec::Spec;

/// コンテキストの表示名。題名があれば `題名（名前）`、無ければ名前だけ。
pub fn context_label(spec: &Spec, name: &str) -> String {
    let context = spec.context_map.iter().flat_map(|m| &m.value.contexts).find(|c| c.name == name);
    match context.map_or("", |c| &c.title) {
        "" => name.to_string(),
        title => format!("{title}（{name}）"),
    }
}

/// 最初の 1 文（最初の「。」まで）。続きがあれば、そのことを付ける。
pub fn first_sentence(text: &str) -> String {
    let text = text.trim();
    match text.split_once('。') {
        Some((first, rest)) if !rest.is_empty() => format!("{first}。（続きは詳細）"),
        _ => text.to_string(),
    }
}

/// 文ごとに分ける。括弧の中の「。」では分けない。
pub fn sentences(text: &str) -> Vec<String> {
    let mut sentences = vec![String::new()];
    let mut depth = 0;
    for c in text.chars() {
        sentences.last_mut().expect("1 つ以上ある").push(c);
        match c {
            '（' | '(' | '「' => depth += 1,
            '）' | ')' | '」' => depth -= 1,
            '。' if depth <= 0 => sentences.push(String::new()),
            _ => {}
        }
    }
    sentences.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// 先頭の limit 字。超えれば切って、続きがあることを付ける。
pub fn shortened(text: &str, limit: usize) -> String {
    match text.char_indices().nth(limit) {
        Some((end, _)) => format!("{}…（続きは詳細）", &text[..end]),
        None => text.to_string(),
    }
}

/// 空なら「（無い）」。
pub fn or_none(text: &str) -> &str {
    if text.is_empty() { "（無い）" } else { text }
}

/// 通しの約束の許容差。
pub fn tolerance_text(tolerance: f64) -> String {
    match tolerance {
        0.0 => "0（ずれを許さない）".to_string(),
        whole if whole.fract() == 0.0 => (whole as i64).to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_are_not_split_in_brackets() {
        assert_eq!(sentences("一（甲。乙）。 二「丙。」丁。三"), ["一（甲。乙）。", "二「丙。」丁。", "三"]);
        assert_eq!((first_sentence(" 一。二。 "), first_sentence("一。")), ("一。（続きは詳細）".to_string(), "一。".to_string()));
    }

    #[test]
    fn long_text_is_cut_by_characters() {
        assert_eq!((shortened("あいう", 3), shortened("あいうえ", 3)), ("あいう".to_string(), "あいう…（続きは詳細）".to_string()));
    }

    #[test]
    fn tolerances() {
        assert_eq!([0.0, 2.0, 0.5].map(tolerance_text), ["0（ずれを許さない）", "2", "0.5"]);
    }
}

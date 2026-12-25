//! 値を HTML・URL・JSON・図に入れられる形にする。

/// HTML の文字と属性に入れる形。
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// URL のパスに入れる形。
pub fn url_path(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b':' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// JSON の文字列。HTML の script の中に埋めるので、`<`・`>`・`&` もそのままにしない。
pub fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' | '>' | '&' | '\0'..='\x1f' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// コードの字体。長いパスを、`/` の後ろで折り返せるようにする。
pub fn code(s: &str) -> String {
    format!("<code>{}</code>", esc(s).replace('/', "/<wbr>"))
}

/// コードの字体の並び。無ければ「―」。
pub fn codes(items: &[String]) -> String {
    if items.is_empty() { "―".into() } else { items.iter().map(|item| code(item)).collect::<Vec<_>>().join(" ") }
}

/// `…` で囲んだ部分を、コードの字体にする。
pub fn marked(s: &str) -> String {
    let parts = s.split('`').enumerate();
    parts.map(|(i, part)| if i % 2 == 1 { format!("<code>{}</code>", esc(part)) } else { esc(part) }).collect()
}

/// 先頭の limit 字。超えれば「…」を付ける。
pub fn head_of(text: &str, limit: usize) -> String {
    let text = text.trim();
    match text.char_indices().nth(limit) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

/// 整数なら小数点を付けない数。
pub fn num(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") }
}

/// 図の箱の幅 width（px）に収まる文字の大きさ。largest を超えず、7 より小さくしない。
pub fn fit(text: &str, width: f64, largest: f64) -> f64 {
    let em: f64 = text.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum();
    (width / em.max(1.0)).min(largest).max(7.0)
}

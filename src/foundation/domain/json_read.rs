//! JSON の読み取り。受領証・フックの入力・テストの出力・設定のファイルを読むときに使う。

use super::json::JsonValue;

/// JSON を 1 つ読む。整数で表せる数は `Int`、ほかの数は `Float` になる。
/// 途中で終わる文字列や、後ろに余りのある文字列は、位置（バイト）を付けた誤りになる。
pub fn parse(src: &str) -> Result<JsonValue, String> {
    let mut r = Reader { src, pos: 0 };
    r.skip_space();
    let v = r.value()?;
    r.skip_space();
    if r.pos != src.len() {
        return Err(format!("{} 文字目の後に余りがあります", r.pos));
    }
    Ok(v)
}

struct Reader<'a> {
    src: &'a str,
    pos: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }

    fn rest(&self) -> &[u8] {
        &self.src.as_bytes()[self.pos..]
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn fail<T>(&self, message: &str) -> Result<T, String> {
        Err(format!("{} 文字目：{message}", self.pos))
    }

    fn value(&mut self) -> Result<JsonValue, String> {
        match self.peek() {
            None => self.fail("値がありません"),
            Some(b'n') => self.word("null", JsonValue::Null),
            Some(b't') => self.word("true", JsonValue::Bool(true)),
            Some(b'f') => self.word("false", JsonValue::Bool(false)),
            Some(b'"') => self.string().map(JsonValue::Str),
            Some(b'[') => self.items(b']', "配列が閉じていません", Self::value).map(JsonValue::Array),
            Some(b'{') => self.items(b'}', "オブジェクトが閉じていません", Self::pair).map(JsonValue::Object),
            Some(_) => self.number(),
        }
    }

    fn word(&mut self, word: &str, v: JsonValue) -> Result<JsonValue, String> {
        if !self.rest().starts_with(word.as_bytes()) {
            return self.fail("読めない値です");
        }
        self.pos += word.len();
        Ok(v)
    }

    /// かっこの中の、コンマで区切った要素を読む。
    fn items<T>(&mut self, close: u8, unclosed: &str, read: impl Fn(&mut Self) -> Result<T, String>) -> Result<Vec<T>, String> {
        self.pos += 1;
        let mut out = vec![];
        self.skip_space();
        if self.peek() == Some(close) {
            self.pos += 1;
            return Ok(out);
        }
        loop {
            self.skip_space();
            out.push(read(self)?);
            self.skip_space();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(c) if c == close => {
                    self.pos += 1;
                    return Ok(out);
                }
                _ => return self.fail(unclosed),
            }
        }
    }

    fn pair(&mut self) -> Result<(String, JsonValue), String> {
        if self.peek() != Some(b'"') {
            return self.fail("キーがありません");
        }
        let key = self.string()?;
        self.skip_space();
        if self.peek() != Some(b':') {
            return self.fail(": がありません");
        }
        self.pos += 1;
        self.skip_space();
        Ok((key, self.value()?))
    }

    fn number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        while matches!(self.peek(), Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')) {
            self.pos += 1;
        }
        let text = &self.src[start..self.pos];
        if text.is_empty() {
            return self.fail("読めない値です");
        }
        if let Ok(i) = text.parse() {
            return Ok(JsonValue::Int(i));
        }
        text.parse().map(JsonValue::Float).or_else(|_| self.fail("数値が読めません"))
    }

    fn string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            // 次の " か \ までは、そのまま写す
            let Some(n) = self.rest().iter().position(|c| matches!(c, b'"' | b'\\')) else {
                self.pos = self.src.len();
                return self.fail("文字列が閉じていません");
            };
            out.push_str(&self.src[self.pos..self.pos + n]);
            self.pos += n + 1;
            if self.src.as_bytes()[self.pos - 1] == b'"' {
                return Ok(out);
            }
            out.push(self.escaped()?);
        }
    }

    /// `\` の後を読む。
    fn escaped(&mut self) -> Result<char, String> {
        let Some(c) = self.peek() else {
            return self.fail("文字列が閉じていません");
        };
        self.pos += 1;
        Ok(match c {
            b'"' | b'\\' | b'/' => char::from(c),
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => self.code_point()?,
            _ => return self.fail("読めないエスケープ文字です"),
        })
    }

    /// `\u` の後の 16 進 4 桁を読む。2 つで 1 文字を表す形（サロゲートペア）も読む。
    fn code_point(&mut self) -> Result<char, String> {
        let mut code = self.hex4()?;
        if (0xD800..0xDC00).contains(&code) && self.rest().starts_with(b"\\u") {
            self.pos += 2;
            let low = self.hex4()?;
            // 後ろの組が範囲の外でも、0.9.19 と同じ値になるように、桁あふれを許して計算する
            code = (0x10000 + ((code - 0xD800) << 10)).wrapping_add(low.wrapping_sub(0xDC00));
        }
        Ok(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let Some(digits) = self.rest().get(..4) else {
            return self.fail("\\u の後が短すぎます");
        };
        let digits = std::str::from_utf8(digits).map_err(|e| e.to_string())?;
        let code = u32::from_str_radix(digits, 16).map_err(|e| e.to_string())?;
        self.pos += 4;
        Ok(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_escapes_and_surrogate_pairs() {
        assert_eq!(parse(r#""\u3042\uD83D\uDE00\/\b""#), Ok(JsonValue::str("あ😀/\u{8}")));
        // 片方だけのサロゲートは、読めない文字の印になる
        assert_eq!(parse(r#""\uD83Dx""#), Ok(JsonValue::str("\u{FFFD}x")));
    }

    #[test]
    fn broken_input_is_an_error_not_a_panic() {
        for src in ["", "[1,", "{\"a\"", "{\"a\":", "{a:1}", "\"\\u12", "\"\\ud800\\u0041", "\"\\u00あ\"", "\"\\", "nul", "1e", "-", "[1 2]", "あ"] {
            assert!(parse(src).is_err(), "{src:?}");
        }
    }
}

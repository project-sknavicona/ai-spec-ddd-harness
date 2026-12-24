//! C に似た書き方の言語（Java・TypeScript・Go）の字句解析。
//! コメント・文字列・テンプレート文字列を正しく飛ばしたうえで、語と記号の列にする。
//! 正規表現で文字列を探すだけだと、コメントや文字列の中の import まで拾ってしまうため。

use std::sync::LazyLock;

use regex::Regex;

/// 語の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ident,
    String,
    Number,
    Punct,
    Comment,
    /// テンプレート文字列（TypeScript の `…`）。中の ${…} は inner に入る
    Template,
}

/// 1 つの語。
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: Kind,
    /// String は引用符を除いた中身、Comment はコメントの中身
    pub text: String,
    pub line: usize,
    /// Template の ${…} の中の語
    pub inner: Vec<Token>,
}

impl Token {
    pub fn new(kind: Kind, text: impl Into<String>, line: usize) -> Token {
        Token { kind, text: text.into(), line, inner: vec![] }
    }
}

/// 言語ごとの違い。
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Java の """…"""
    pub text_blocks: bool,
    /// TypeScript の `…`
    pub templates: bool,
    /// TypeScript の正規表現の書き方（/…/）
    pub regex: bool,
    /// Go の生の文字列 `…`（逃がし文字も ${…} も無く、複数行にまたがる）
    pub raw_strings: bool,
}

/// 字句解析を行う。閉じていない文字列やコメントは、ファイルの終わりまでとする。
pub fn lex(src: &str, opt: Options) -> Vec<Token> {
    let mut l = Lexer { src: src.as_bytes(), pos: 0, line: 1, opt };
    l.run(false)
}

/// コメントを除いた語の列を返す。
pub fn code(ts: &[Token]) -> Vec<Token> {
    ts.iter().filter(|t| t.kind != Kind::Comment).cloned().collect()
}

struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
    line: usize,
    opt: Options,
}

/// バイト列を文字列にする（Go の string(b) と同じく、壊れたところは置き換える）。
fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Go の string(c)（c は byte）。0x80 以上は、同じ番号の文字（Latin-1）になる。
pub(crate) fn byte_str(c: u8) -> String {
    char::from(c).to_string()
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

impl Lexer<'_> {
    fn peek(&self, n: usize) -> u8 {
        self.src.get(self.pos + n).copied().unwrap_or(0)
    }

    fn advance(&mut self, n: usize) {
        for _ in 0..n {
            if self.pos >= self.src.len() {
                break;
            }
            if self.src[self.pos] == b'\n' {
                self.line += 1;
            }
            self.pos += 1;
        }
    }

    /// 語の列を作る。in_template なら、対応する } で止まる（テンプレート文字列の ${…} の中）。
    fn run(&mut self, in_template: bool) -> Vec<Token> {
        let mut out: Vec<Token> = vec![];
        let mut depth = 0usize;
        while self.pos < self.src.len() {
            let c = self.src[self.pos];
            if matches!(c, b'\n' | b' ' | b'\t' | b'\r' | 0x0c) {
                self.advance(1);
            } else if c == b'/' && self.peek(1) == b'/' {
                let (start, line) = (self.pos + 2, self.line);
                while self.pos < self.src.len() && self.src[self.pos] != b'\n' {
                    self.pos += 1;
                }
                let start = start.min(self.pos);
                out.push(Token::new(Kind::Comment, text(&self.src[start..self.pos]), line));
            } else if c == b'/' && self.peek(1) == b'*' {
                let (start, line) = (self.pos + 2, self.line);
                let end = find(&self.src[start..], b"*/").unwrap_or(self.src.len() - start);
                let t = text(&self.src[start..start + end]);
                self.advance(2 + end + 2);
                out.push(Token::new(Kind::Comment, t, line));
            } else if self.opt.text_blocks && c == b'"' && self.peek(1) == b'"' && self.peek(2) == b'"' {
                let (start, line) = (self.pos + 3, self.line);
                let start = start.min(self.src.len());
                let end = find(&self.src[start..], b"\"\"\"").unwrap_or(self.src.len() - start);
                let t = text(&self.src[start..start + end]);
                self.advance(3 + end + 3);
                out.push(Token::new(Kind::String, t, line));
            } else if self.opt.regex && c == b'\'' && !self.closed_on_line(c) {
                // JSX の文のアポストロフィ（<p>Don't</p>）。文字列として読むと、行の残りの括弧を読み落とす
                out.push(Token::new(Kind::Punct, "'", self.line));
                self.advance(1);
            } else if c == b'"' || c == b'\'' {
                let t = self.quoted(c);
                out.push(t);
            } else if self.opt.raw_strings && c == b'`' {
                let (start, line) = (self.pos + 1, self.line);
                let end = self.src[start..].iter().position(|&b| b == b'`').unwrap_or(self.src.len() - start);
                let t = text(&self.src[start..start + end]);
                self.advance(1 + end + 1);
                out.push(Token::new(Kind::String, t, line));
            } else if self.opt.templates && c == b'`' {
                let t = self.template();
                out.push(t);
            } else if self.opt.regex && c == b'/' && regex_allowed(&out) {
                let t = self.regex();
                out.push(t);
            } else if in_template && c == b'{' {
                depth += 1;
                out.push(Token::new(Kind::Punct, "{", self.line));
                self.advance(1);
            } else if in_template && c == b'}' {
                if depth == 0 {
                    self.advance(1);
                    return out;
                }
                depth -= 1;
                out.push(Token::new(Kind::Punct, "}", self.line));
                self.advance(1);
            } else if is_ident_start(&self.src[self.pos..]) {
                let (start, line) = (self.pos, self.line);
                while self.pos < self.src.len() && is_ident_part(&self.src[self.pos..]) {
                    self.pos += decode_rune(&self.src[self.pos..]).1;
                }
                out.push(Token::new(Kind::Ident, text(&self.src[start..self.pos]), line));
            } else if c.is_ascii_digit() {
                let (start, line) = (self.pos, self.line);
                while self.pos < self.src.len() && (is_ident_part(&self.src[self.pos..]) || self.src[self.pos] == b'.') {
                    self.pos += 1;
                }
                out.push(Token::new(Kind::Number, text(&self.src[start..self.pos]), line));
            } else {
                out.push(Token::new(Kind::Punct, byte_str(c), self.line));
                self.advance(1);
            }
        }
        out
    }

    /// 今の位置の引用符 q が、同じ行で閉じているか（行の継続 \\ + 改行は閉じていなくてもよい）。
    fn closed_on_line(&self, q: u8) -> bool {
        let mut i = self.pos + 1;
        while i < self.src.len() {
            match self.src[i] {
                b'\\' => i += 1,
                b'\n' => return false,
                c if c == q => return true,
                _ => {}
            }
            i += 1;
        }
        false
    }

    fn quoted(&mut self, q: u8) -> Token {
        let line = self.line;
        self.advance(1);
        let mut b = vec![];
        while self.pos < self.src.len() {
            let c = self.src[self.pos];
            if c == b'\\' && self.pos + 1 < self.src.len() {
                b.push(self.src[self.pos + 1]);
                self.advance(2);
                continue;
            }
            if c == q {
                self.advance(1);
                break;
            }
            if c == b'\n' {
                // 閉じていない文字列は行の終わりまで
                break;
            }
            b.push(c);
            self.advance(1);
        }
        Token::new(Kind::String, text(&b), line)
    }

    fn template(&mut self) -> Token {
        let mut t = Token::new(Kind::Template, "", self.line);
        self.advance(1);
        let mut b = vec![];
        while self.pos < self.src.len() {
            let c = self.src[self.pos];
            if c == b'\\' && self.pos + 1 < self.src.len() {
                b.push(self.src[self.pos + 1]);
                self.advance(2);
                continue;
            }
            if c == b'`' {
                self.advance(1);
                break;
            }
            if c == b'$' && self.peek(1) == b'{' {
                self.advance(2);
                let inner = self.run(true);
                t.inner.extend(inner);
                continue;
            }
            b.push(c);
            self.advance(1);
        }
        t.text = text(&b);
        t
    }

    fn regex(&mut self) -> Token {
        let line = self.line;
        self.advance(1);
        let mut in_class = false;
        while self.pos < self.src.len() {
            let c = self.src[self.pos];
            if c == b'\\' {
                self.advance(2);
                continue;
            }
            if c == b'\n' {
                break;
            }
            if c == b'[' {
                in_class = true;
            } else if c == b']' {
                in_class = false;
            } else if c == b'/' && !in_class {
                self.advance(1);
                // フラグ
                while self.pos < self.src.len() && is_ident_part(&self.src[self.pos..]) {
                    self.pos += 1;
                }
                break;
            }
            self.advance(1);
        }
        Token::new(Kind::Punct, "/regex/", line)
    }
}

/// 直前の語から、/ が割り算ではなく正規表現の始まりかを決める。
fn regex_allowed(prev: &[Token]) -> bool {
    for t in prev.iter().rev() {
        match t.kind {
            Kind::Comment => continue,
            Kind::Ident => {
                return matches!(
                    t.text.as_str(),
                    "return" | "typeof" | "case" | "do" | "else" | "in" | "of" | "new" | "delete" | "void" | "throw" | "yield" | "await"
                );
            }
            Kind::Number | Kind::String | Kind::Template => return false,
            // < の後の / は、JSX の閉じるタグ（</p>）
            Kind::Punct => return !matches!(t.text.as_str(), ")" | "]" | "}" | "<"),
        }
    }
    true
}

/// Go の utf8.DecodeRuneInString。壊れたバイトは U+FFFD（1 バイト）とする。
pub(crate) fn decode_rune(b: &[u8]) -> (char, usize) {
    if b.is_empty() {
        return ('\u{FFFD}', 0);
    }
    let n = match b[0] {
        0x00..=0x7f => return (b[0] as char, 1),
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return ('\u{FFFD}', 1),
    };
    if b.len() < n {
        return ('\u{FFFD}', 1);
    }
    match std::str::from_utf8(&b[..n]) {
        Ok(s) => (s.chars().next().unwrap(), n),
        Err(_) => ('\u{FFFD}', 1),
    }
}

static RE_LETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{L}$").unwrap());
static RE_DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{Nd}$").unwrap());

/// Go の unicode.IsLetter（一般カテゴリー L）。
pub(crate) fn is_letter(r: char) -> bool {
    if r.is_ascii() {
        return r.is_ascii_alphabetic();
    }
    let mut buf = [0u8; 4];
    RE_LETTER.is_match(r.encode_utf8(&mut buf))
}

/// Go の unicode.IsDigit（一般カテゴリー Nd）。
pub(crate) fn is_digit(r: char) -> bool {
    if r.is_ascii() {
        return r.is_ascii_digit();
    }
    let mut buf = [0u8; 4];
    RE_DIGIT.is_match(r.encode_utf8(&mut buf))
}

fn is_ident_start(s: &[u8]) -> bool {
    let (r, _) = decode_rune(s);
    r == '_' || r == '$' || is_letter(r)
}

fn is_ident_part(s: &[u8]) -> bool {
    let (r, _) = decode_rune(s);
    r == '_' || r == '$' || is_letter(r) || is_digit(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(ts: &[Token], k: Kind) -> Vec<String> {
        ts.iter().filter(|t| t.kind == k).map(|t| t.text.clone()).collect()
    }

    // 文字列・コメントの中の語を、コードの語として読まない（import や class を誤って拾わないため）。
    #[test]
    fn lex_strings_and_comments() {
        let src = "import a; // import b\n/* class C */ String s = \"import \\\"d\\\"\"; char c = '\\'';\nclass E {}\n";
        let ts = lex(src, Options::default());
        let code_s = kinds(&code(&ts), Kind::Ident).join(" ");
        assert_eq!(code_s, "import a String s char c class E", "コードの語が違います");
        let got = kinds(&ts, Kind::String);
        assert!(got.len() == 2 && (got[0] == r#"import \"d\""# || got[0] == r#"import "d""#), "文字列が違います：{got:?}");
        assert_eq!(kinds(&ts, Kind::Comment).len(), 2, "コメントが違います");
        for x in &ts {
            if x.kind == Kind::Ident && x.text == "E" {
                assert_eq!(x.line, 3, "行の数え方が違います");
            }
        }
    }

    // Java のテキストブロック（"""…"""）の中は、複数行でも文字列。
    #[test]
    fn lex_java_text_block() {
        let src = "String q = \"\"\"\n  import x;\n  class Y\n  \"\"\";\nclass Z {}\n";
        let ts = lex(src, Options { text_blocks: true, ..Default::default() });
        assert_eq!(kinds(&code(&ts), Kind::Ident).join(" "), "String q class Z", "テキストブロックの中を読んでいます");
    }

    // TypeScript のテンプレート文字列（`…${式}…`）と正規表現（/…/）。
    #[test]
    fn lex_typescript() {
        let src = "const a = `import ${b} from x`;\nconst r = /import \\/c/g;\nconst d = e / f / g;\nimport h from 'i';\n";
        let ts = lex(src, Options { templates: true, regex: true, ..Default::default() });
        assert_eq!(kinds(&code(&ts), Kind::Ident).join(" "), "const a const r const d e f g import h from");
        let inner: Vec<String> = ts.iter().filter(|x| x.kind == Kind::Template).flat_map(|x| kinds(&x.inner, Kind::Ident)).collect();
        assert_eq!(inner.join(" "), "b", "テンプレートの ${{}} の中の語が違います");
        assert_eq!(kinds(&ts, Kind::String), vec!["i"]);
    }

    // 閉じていない文字列・コメントは、ファイルの終わりまでとする（止まらない）。
    #[test]
    fn lex_unclosed() {
        for src in ["a \"b", "a /* b", "a `b ${c", "a //", "a /*"] {
            let ts = lex(src, Options { templates: true, ..Default::default() });
            assert!(!ts.is_empty() && ts[0].text == "a", "{src:?} を読めません：{ts:?}");
        }
    }

    // Go の生の文字列（`…`）は、複数行でも文字列で、行の数え方を崩さない。
    #[test]
    fn lex_go_raw_string() {
        let src = "var s = `import \"x\"\nfunc F() {}`\ntype T int\n";
        let ts = lex(src, Options { raw_strings: true, ..Default::default() });
        assert_eq!(kinds(&code(&ts), Kind::Ident).join(" "), "var s type T int");
        let t = ts.iter().find(|t| t.text == "T").unwrap();
        assert_eq!(t.line, 3);
    }

    // 日本語の名前も 1 語として読む。
    #[test]
    fn lex_unicode_ident() {
        let ts = lex("class 注文ー {}", Options::default());
        assert_eq!(kinds(&ts, Kind::Ident), vec!["class", "注文ー"]);
        assert!(is_letter('ー') && !is_letter('〇') && is_digit('０'));
    }
}

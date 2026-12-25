//! C に似た書き方の言語（Go・Java・TypeScript）の字句解析。
//! 文字列とコメントの中の語を、コードの語として読まないために、正規表現ではなく字句解析で読む。

use super::cursor::{Cursor, continues_word, first_char, lossy, starts_word};
use super::token::{Token, TokenKind};

/// 言語ごとの書き方の違い。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    /// `` `…` `` は、エスケープ文字の無い、複数行の文字列
    Go,
    /// `"""…"""` は、複数行の文字列
    Java,
    /// `` `…${式}…` `` のテンプレート文字列と、正規表現 `/…/`
    TypeScript,
    /// 設定ファイル（コメントのある JSON）
    Json,
}

/// 語に分ける。閉じていないコメントと複数行の文字列は、ファイルの終わりまでとする。
pub fn lex(src: &str, syntax: Syntax) -> Vec<Token> {
    Lexer { at: Cursor::new(src), syntax }.tokens(false)
}

fn starts_identifier(c: char) -> bool {
    c == '$' || starts_word(c)
}

fn continues_identifier(c: char) -> bool {
    c == '$' || continues_word(c)
}

struct Lexer<'a> {
    at: Cursor<'a>,
    syntax: Syntax,
}

impl Lexer<'_> {
    /// 語の列を読む。in_template なら、テンプレート文字列の `${` に対応する `}` で止まる。
    fn tokens(&mut self, in_template: bool) -> Vec<Token> {
        let typescript = self.syntax == Syntax::TypeScript;
        let mut out: Vec<Token> = vec![];
        let mut depth = 0usize;
        while !self.at.at_end() {
            let (byte, line) = (self.at.peek(0), self.at.line);
            let token = match byte {
                b'\n' | b' ' | b'\t' | b'\r' | 0x0c => {
                    self.at.advance(1);
                    continue;
                }
                b'/' if self.at.peek(1) == b'/' => {
                    self.at.advance(2);
                    Token::new(TokenKind::Comment, self.at.take_while(|b| b != b'\n'), line)
                }
                b'/' if self.at.peek(1) == b'*' => Token::new(TokenKind::Comment, self.enclosed(2, "*/"), line),
                b'"' if self.syntax == Syntax::Java && self.at.starts_with("\"\"\"") => Token::new(TokenKind::String, self.enclosed(3, "\"\"\""), line),
                // JSX の文のアポストロフィ（<p>Don't</p>）。文字列として読むと、行の残りの括弧を読み落とす
                b'\'' if typescript && !self.closes_on_line() => self.symbol(),
                b'"' | b'\'' => Token::new(TokenKind::String, self.quoted(byte), line),
                b'`' if self.syntax == Syntax::Go => Token::new(TokenKind::String, self.enclosed(1, "`"), line),
                b'`' if typescript => Token::new(TokenKind::Template, self.template(), line),
                b'/' if typescript && regex_can_start(&out) => {
                    self.skip_regex();
                    Token::new(TokenKind::Symbol, "/regex/", line)
                }
                b'}' if in_template && depth == 0 => {
                    self.at.advance(1);
                    return out;
                }
                b'{' | b'}' if in_template => {
                    depth = if byte == b'{' { depth + 1 } else { depth - 1 };
                    self.symbol()
                }
                _ if starts_identifier(first_char(self.at.rest()).0) => {
                    Token::new(TokenKind::Identifier, self.at.take_identifier(continues_identifier), line)
                }
                b'0'..=b'9' => self.number(),
                _ => self.symbol(),
            };
            out.push(token);
        }
        out
    }

    /// 1 バイトの記号。ASCII でない文字は、バイトごとに別の記号になる。
    fn symbol(&mut self) -> Token {
        let token = Token::new(TokenKind::Symbol, char::from(self.at.peek(0)), self.at.line);
        self.at.advance(1);
        token
    }

    /// 数。日本語の文字が続くときは、その 1 バイト目までで切る。
    fn number(&mut self) -> Token {
        let (rest, line) = (self.at.rest(), self.at.line);
        let n = (0..rest.len()).take_while(|&i| rest[i] == b'.' || continues_identifier(first_char(&rest[i..]).0)).count();
        Token::new(TokenKind::Number, self.at.take(n), line)
    }

    /// open バイトの始まりの印から、close までの中身。
    fn enclosed(&mut self, open: usize, close: &str) -> String {
        self.at.advance(open);
        let text = self.at.take(self.at.find(close));
        self.at.advance(close.len());
        text
    }

    /// 今の位置の `'` が、同じ行で閉じているか。
    fn closes_on_line(&self) -> bool {
        let mut rest = self.at.rest()[1..].iter();
        while let Some(b) = rest.next() {
            match b {
                b'\\' => _ = rest.next(),
                b'\n' => return false,
                b'\'' => return true,
                _ => {}
            }
        }
        false
    }

    /// 1 行の文字列。閉じていなければ、行の終わりまでとする。
    fn quoted(&mut self, quote: u8) -> String {
        self.at.advance(1);
        let mut content = vec![];
        while !self.at.at_end() && self.at.peek(0) != b'\n' {
            if self.at.peek(0) == quote {
                self.at.advance(1);
                break;
            }
            self.string_byte(&mut content);
        }
        lossy(&content)
    }

    /// テンプレート文字列の、`${…}` を除いた中身。
    fn template(&mut self) -> String {
        self.at.advance(1);
        let mut content = vec![];
        while !self.at.at_end() {
            if self.at.peek(0) == b'`' {
                self.at.advance(1);
                break;
            }
            if self.at.starts_with("${") {
                self.at.advance(2);
                self.tokens(true);
            } else {
                self.string_byte(&mut content);
            }
        }
        lossy(&content)
    }

    /// 文字列の中の 1 バイト。`\` の後は、次のバイトをそのまま読む。
    fn string_byte(&mut self, content: &mut Vec<u8>) {
        let escaped = self.at.peek(0) == b'\\' && self.at.rest().len() > 1;
        content.push(self.at.peek(usize::from(escaped)));
        self.at.advance(1 + usize::from(escaped));
    }

    /// 正規表現（`/…/` とフラグ）を飛ばす。閉じていなければ、行の終わりまでとする。
    fn skip_regex(&mut self) {
        self.at.advance(1);
        let mut in_class = false;
        while !self.at.at_end() && self.at.peek(0) != b'\n' {
            match self.at.peek(0) {
                b'\\' => self.at.advance(1),
                b'[' => in_class = true,
                b']' => in_class = false,
                b'/' if !in_class => {
                    self.at.advance(1);
                    let rest = self.at.rest();
                    self.at.advance((0..rest.len()).take_while(|&i| continues_identifier(first_char(&rest[i..]).0)).count());
                    return;
                }
                _ => {}
            }
            self.at.advance(1);
        }
    }
}

/// 直前の語から、`/` が割り算ではなく正規表現の始まりかを決める。
fn regex_can_start(before: &[Token]) -> bool {
    const WORDS: [&str; 13] =
        ["return", "typeof", "case", "do", "else", "in", "of", "new", "delete", "void", "throw", "yield", "await"];
    let Some(last) = before.iter().rev().find(|t| t.kind != TokenKind::Comment) else { return true };
    match last.kind {
        TokenKind::Identifier => WORDS.contains(&last.text.as_str()),
        // `<` の後の `/` は、JSX の閉じるタグ（</p>）
        TokenKind::Symbol => !matches!(last.text.as_str(), ")" | "]" | "}" | "<"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(src: &str, syntax: Syntax) -> String {
        let tokens = lex(src, syntax);
        tokens.iter().filter(|t| t.is_identifier()).map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ")
    }

    fn strings(src: &str, syntax: Syntax) -> Vec<String> {
        lex(src, syntax).into_iter().filter(|t| t.kind == TokenKind::String).map(|t| t.text).collect()
    }

    #[test]
    fn words_in_strings_and_comments_are_not_code() {
        let src = "import a; // import b\n/* class C\n */ String s = \"import \\\"d\\\"\"; char c = '\\'';\nclass E {}\n";
        assert_eq!(words(src, Syntax::Java), "import a String s char c class E");
        assert_eq!(strings(src, Syntax::Java), ["import \"d\"", "'"]);
        assert_eq!(lex(src, Syntax::Java).iter().find(|t| t.text == "E").unwrap().line, 4);
    }

    #[test]
    fn multi_line_strings() {
        assert_eq!(words("String q = \"\"\"\n import x;\n \"\"\";\nclass Z {}", Syntax::Java), "String q class Z");
        let go = lex("var s = `import \"x\"\nfunc F() {}`\ntype T int\n", Syntax::Go);
        assert_eq!(go.iter().find(|t| t.text == "T").unwrap().line, 3);
        assert_eq!(words("var s = `func F`; type T", Syntax::Go), "var s type T");
    }

    #[test]
    fn templates_and_regexes() {
        let src = "const a = `import ${b + `${c}`} from x`;\nconst r = /import \\/c[/]/g;\nconst d = e / f / g;\nimport h from 'i';\n<p>Don't</p>\n";
        assert_eq!(words(src, Syntax::TypeScript), "const a const r const d e f g import h from p Don t p");
        assert_eq!(strings(src, Syntax::TypeScript), ["i"]);
    }

    #[test]
    fn unclosed_input_ends() {
        for src in ["a \"b", "a /* b", "a `b ${c", "a //", "a /*", "a '", "a \"\\", "a \"\"\"", "a /[", "a = /\\"] {
            for syntax in [Syntax::Go, Syntax::Java, Syntax::TypeScript, Syntax::Json] {
                assert_eq!(lex(src, syntax)[0].text, "a", "{src:?}");
            }
        }
    }

    #[test]
    fn japanese_identifiers() {
        assert_eq!(words("class 注文ー {}、x", Syntax::Java), "class 注文ー x");
    }
}

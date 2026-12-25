//! ソースを分けた語と、語の列を調べる処理。

/// 語の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Identifier,
    /// 引用符を除いた中身
    String,
    Number,
    Symbol,
    /// `//` や `/*` を除いた中身
    Comment,
    /// TypeScript のテンプレート文字列。`${…}` の中の語は含まない
    Template,
    /// Python の論理行の終わり（括弧の中の改行と、`\` による継続は含まない）
    Newline,
}

/// 1 つの語。line は、語の始まりの行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub text: String,
    pub line: usize,
}

impl Token {
    pub fn new(kind: TokenKind, text: impl Into<String>, line: usize) -> Token {
        Token { kind, text: text.into(), line }
    }

    pub fn is_identifier(&self) -> bool {
        self.kind == TokenKind::Identifier
    }

    pub fn is_symbol(&self, text: &str) -> bool {
        self.kind == TokenKind::Symbol && self.text == text
    }

    /// 識別子と記号の字面。文字列などの中身が括弧や区切りでも取り違えないように、ほかの種類は空にする。
    pub fn code_text(&self) -> &str {
        match self.kind {
            TokenKind::Identifier | TokenKind::Symbol => &self.text,
            _ => "",
        }
    }

    /// 語の終わりの行。
    pub fn end_line(&self) -> usize {
        self.line + self.text.matches('\n').count()
    }
}

/// 名前と、その行。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NameAt {
    pub name: String,
    pub line: usize,
}

/// コメントを除いた語の列。
pub fn without_comments(tokens: &[Token]) -> Vec<Token> {
    tokens.iter().filter(|t| t.kind != TokenKind::Comment).cloned().collect()
}

/// i 番目の語の字面。種類は問わない。無ければ空。
pub fn text_at(tokens: &[Token], i: usize) -> &str {
    tokens.get(i).map_or("", |t| &t.text)
}

/// i 番目の識別子か記号の字面。ほかの種類か、無ければ空。
pub fn code_at(tokens: &[Token], i: usize) -> &str {
    tokens.get(i).map_or("", Token::code_text)
}

/// i 番目が識別子か。
pub fn is_identifier_at(tokens: &[Token], i: usize) -> bool {
    tokens.get(i).is_some_and(Token::is_identifier)
}

/// `a.b.C` の形の名前を読み、名前と次の位置を返す。名前が無ければ空。
pub fn dotted_name(tokens: &[Token], mut i: usize) -> (String, usize) {
    let mut parts: Vec<&str> = vec![];
    while is_identifier_at(tokens, i) {
        parts.push(&tokens[i].text);
        i += 1;
        if text_at(tokens, i) != "." || !is_identifier_at(tokens, i + 1) {
            break;
        }
        i += 1;
    }
    (parts.join("."), i)
}

/// 開きかっこ tokens[open] に対応する、閉じかっこの次の位置。閉じていなければ None。
pub fn after_group(tokens: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (i, t) in tokens.iter().enumerate().skip(open).filter(|(_, t)| t.kind == TokenKind::Symbol) {
        match t.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

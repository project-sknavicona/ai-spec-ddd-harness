//! Go の構文のうち、観測事実に要る部分（package・import・型の宣言・関数とその直前のコメント・名前の参照）。
//! 関数の中の文法は確かめない。

use super::c_lexer::{Syntax, lex};
use super::token::{NameAt, Token, TokenKind};

/// Go のファイル。
#[derive(Debug, Default)]
pub struct GoFile {
    pub package: NameAt,
    pub imports: Vec<GoImport>,
    /// トップレベルの型の宣言
    pub types: Vec<NameAt>,
    pub functions: Vec<GoFunction>,
    /// `名前.名前` の並び（別のパッケージの型の候補）。`a.b.c` の `b.c` は含まない
    pub references: Vec<GoReference>,
    /// コメントを除いた語
    pub code: Vec<Token>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoImport {
    pub path: String,
    /// import に付けた名前（`_` と `.` を含む）。付けていなければ空
    pub alias: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoFunction {
    pub name: String,
    pub has_receiver: bool,
    /// `func` の行
    pub line: usize,
    /// 直前のコメント（doc コメント）
    pub doc: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoReference {
    pub package: String,
    pub name: String,
    pub line: usize,
}

/// ファイルを読む。構文として読めなければ None。
pub fn parse(src: &str) -> Option<GoFile> {
    let all = lex(src.strip_prefix('\u{feff}').unwrap_or(src), Syntax::Go);
    let code = with_semicolons(&all);
    Parser { all: &all, code: &code, at: 0, file: GoFile::default() }.file()
}

/// コードの語。all_index は、もとの語の列の中の位置（足した `;` には無い）。
struct CodeToken {
    token: Token,
    all_index: Option<usize>,
}

/// コメントを除き、言語の決まりのとおり、行の終わりに `;` を足す。
fn with_semicolons(all: &[Token]) -> Vec<CodeToken> {
    let mut out: Vec<CodeToken> = vec![];
    let semicolon = |last: &Token| CodeToken { token: Token::new(TokenKind::Symbol, ";", last.end_line()), all_index: None };
    let mut after_line_break = false;
    for (i, t) in all.iter().enumerate() {
        if t.kind == TokenKind::Comment {
            after_line_break |= t.text.contains('\n');
            continue;
        }
        if let Some(last) = out.last().map(|c| &c.token) {
            let before = out.len().checked_sub(2).map(|i| &out[i].token);
            if (after_line_break || last.end_line() < t.line) && ends_statement(last, before) {
                out.push(semicolon(last));
            }
        }
        after_line_break = false;
        out.push(CodeToken { token: t.clone(), all_index: Some(i) });
    }
    if let Some(last) = out.last().map(|c| &c.token).filter(|t| t.text != ";") {
        out.push(semicolon(last));
    }
    out
}

/// 行の最後の語が t のとき、そこで文が終わるか。before は t の前の語（`++` と `--` を見分けるのに使う）。
fn ends_statement(t: &Token, before: Option<&Token>) -> bool {
    const CONTINUES: [&str; 21] = [
        "package", "import", "func", "type", "var", "const", "struct", "interface", "map", "chan", "if", "else", "for", "switch",
        "select", "case", "default", "go", "defer", "range", "goto",
    ];
    match t.kind {
        TokenKind::Identifier => !CONTINUES.contains(&t.text.as_str()),
        TokenKind::String | TokenKind::Number => true,
        TokenKind::Symbol => match t.text.as_str() {
            ")" | "]" | "}" => true,
            "+" | "-" => before.is_some_and(|b| b.is_symbol(&t.text) && b.line == t.line),
            _ => false,
        },
        _ => false,
    }
}

struct Parser<'a> {
    all: &'a [Token],
    code: &'a [CodeToken],
    at: usize,
    file: GoFile,
}

impl Parser<'_> {
    fn token(&self, i: usize) -> Option<&Token> {
        self.code.get(i).map(|c| &c.token)
    }

    fn text(&self, i: usize) -> &str {
        self.token(i).map_or("", Token::code_text)
    }

    /// i 番目の識別子と、その行。
    fn name(&self, i: usize) -> Option<NameAt> {
        self.token(i).filter(|t| t.is_identifier()).map(|t| NameAt { name: t.text.clone(), line: t.line })
    }

    fn file(mut self) -> Option<GoFile> {
        if self.text(0) != "package" || self.text(2) != ";" {
            return None;
        }
        self.file.package = self.name(1)?;
        self.at = 3;
        while let Some(token) = self.token(self.at) {
            if token.text == ";" {
                self.at += 1;
                continue;
            }
            match self.name(self.at)?.name.as_str() {
                "import" => self.grouped(Self::import)?,
                "type" => self.grouped(Self::type_declaration)?,
                "func" => self.function()?,
                "var" | "const" if self.text(self.at + 1) == "(" => self.at = self.after_group(self.at + 1)?,
                "var" | "const" => self.at = self.after_declaration(self.at + 1, false)?,
                _ => return None,
            }
        }
        self.file.references = self.references();
        self.file.code = self.code.iter().filter(|c| c.all_index.is_some()).map(|c| c.token.clone()).collect();
        Some(self.file)
    }

    /// `import`・`type` の後の、1 つの宣言か、`( … )` の中の宣言の並び。read には、かっこの中かを渡す。
    fn grouped(&mut self, read: fn(&mut Self, bool) -> Option<()>) -> Option<()> {
        self.at += 1;
        if self.text(self.at) != "(" {
            return read(self, false);
        }
        self.at += 1;
        while self.text(self.at) != ")" {
            if self.text(self.at) == ";" {
                self.at += 1;
            } else {
                read(self, true)?;
            }
        }
        self.at += 1;
        Some(())
    }

    /// `[名前] "パス"`。
    fn import(&mut self, _in_group: bool) -> Option<()> {
        let first = self.token(self.at)?.clone();
        let has_alias = first.is_identifier() || first.text == ".";
        self.at += usize::from(has_alias);
        let path = self.token(self.at).filter(|t| t.kind == TokenKind::String)?.text.clone();
        self.file.imports.push(GoImport { path, alias: if has_alias { first.text } else { String::new() }, line: first.line });
        self.at += 1;
        match self.token(self.at)?.text.as_str() {
            ";" => self.at += 1,
            ")" => {}
            _ => return None,
        }
        Some(())
    }

    fn type_declaration(&mut self, in_group: bool) -> Option<()> {
        let name = self.name(self.at)?;
        self.file.types.push(name);
        self.at = self.after_declaration(self.at + 1, in_group)?;
        Some(())
    }

    fn function(&mut self) -> Option<()> {
        let keyword = self.at;
        let has_receiver = self.text(keyword + 1) == "(";
        let name_at = if has_receiver { self.after_group(keyword + 1)? } else { keyword + 1 };
        let name = self.name(name_at)?.name;
        let doc = self.code[keyword].all_index.map_or(String::new(), |i| doc_comment(self.all, i));
        self.file.functions.push(GoFunction { name, has_receiver, line: self.code[keyword].token.line, doc });
        self.at = self.after_declaration(name_at + 1, false)?;
        Some(())
    }

    /// 開きかっこに対応する閉じかっこの次の位置。かっこの種類が合わなければ None。
    fn after_group(&self, open: usize) -> Option<usize> {
        let mut nesting = Nesting::default();
        for i in open..self.code.len() {
            nesting.read(self.token(i)?)?;
            if nesting.is_outside() {
                return Some(i + 1);
            }
        }
        None
    }

    /// 宣言の残りを、かっこの外の `;` の次まで飛ばす。in_group なら、並びを閉じる `)` の位置でも止まる。
    fn after_declaration(&self, from: usize, in_group: bool) -> Option<usize> {
        let mut nesting = Nesting::default();
        for i in from..self.code.len() {
            let t = self.token(i)?;
            if nesting.is_outside() && t.is_symbol(";") {
                return Some(i + 1);
            }
            if nesting.is_outside() && in_group && t.is_symbol(")") {
                return Some(i);
            }
            nesting.read(t)?;
        }
        (nesting.is_outside() && !in_group).then_some(from.max(self.code.len()))
    }

    fn references(&self) -> Vec<GoReference> {
        let is_dot = |i: usize| self.token(i).is_some_and(|t| t.is_symbol("."));
        let starts = (0..self.code.len()).filter(|&i| is_dot(i + 1) && !(i > 0 && is_dot(i - 1)));
        starts.filter_map(|i| Some((self.name(i)?, self.name(i + 2)?))).map(|(p, n)| GoReference { package: p.name, name: n.name, line: n.line }).collect()
    }
}

/// 開いているかっこの並び。
#[derive(Default)]
struct Nesting(Vec<&'static str>);

impl Nesting {
    /// 語を読む。対応の合わない閉じかっこなら None。
    fn read(&mut self, t: &Token) -> Option<()> {
        match if t.kind == TokenKind::Symbol { t.text.as_str() } else { "" } {
            "(" => self.0.push(")"),
            "[" => self.0.push("]"),
            "{" => self.0.push("}"),
            ")" | "]" | "}" => return (self.0.pop()? == t.text).then_some(()),
            _ => {}
        }
        Some(())
    }

    fn is_outside(&self) -> bool {
        self.0.is_empty()
    }
}

/// all[keyword] の直前のコメントのうち、Go の決まりで doc コメントになるもの。
/// 空の行を挟まずに並んだコメントのまとまりが、すぐ上の行で終わっていれば doc コメント。
/// 前の語と同じ行から始まるコメントのまとまりは、前の語の行末のコメントなので含めない。
fn doc_comment(all: &[Token], keyword: usize) -> String {
    let start = all[..keyword].iter().rposition(|t| t.kind != TokenKind::Comment).map_or(0, |i| i + 1);
    let mut comments = &all[start..keyword];
    if let Some(before) = start.checked_sub(1).map(|i| all[i].end_line())
        && comments.first().is_some_and(|c| c.line == before)
    {
        let mut end = before;
        while let Some((first, rest)) = comments.split_first().filter(|(c, _)| c.line <= end) {
            end = first.end_line();
            comments = rest;
        }
    }
    let last_gap = (1..comments.len()).rev().find(|&i| comments[i].line > comments[i - 1].end_line() + 1).unwrap_or(0);
    match comments.last() {
        Some(last) if last.end_line() + 1 == all[keyword].line => {
            comments[last_gap..].iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join("\n")
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declarations_and_doc_comments() {
        let src = "package a\nimport (\n\t. \"x/dot\"\n\talias \"x/alias\"\n)\nvar s = `type No int\nfunc TestNo() {}`\ntype (\n\tA struct {\n\t\tf int\n\t}\n\tB[T any] interface{ M() T }\n)\nfunc (b B) Method() {}\nvar x = 1 // 行末\n// 一\n//\n// 二\nfunc TestDoc(t *T) {}\n// 離れている\n\nfunc TestFar() {}\n/* 複数\n行 */\nfunc TestBlock[T any]() {}\n";
        let file = parse(src).unwrap();
        let imports: Vec<_> = file.imports.iter().map(|i| (i.path.as_str(), i.alias.as_str(), i.line)).collect();
        assert_eq!(imports, [("x/dot", ".", 3), ("x/alias", "alias", 4)]);
        assert_eq!(file.types.iter().map(|t| (t.name.as_str(), t.line)).collect::<Vec<_>>(), [("A", 9), ("B", 12)]);
        let functions: Vec<_> = file.functions.iter().map(|f| (f.name.as_str(), f.has_receiver, f.line, f.doc.as_str())).collect();
        let want = [("Method", true, 14, ""), ("TestDoc", false, 19, " 一\n\n 二"), ("TestFar", false, 22, ""), ("TestBlock", false, 25, " 複数\n行 ")];
        assert_eq!(functions, want);
    }

    #[test]
    fn broken_files_are_not_read() {
        for src in ["", "package x\nfunc {\n", "x := 1\n", "package x\ntype A struct {\n", "package x\nfunc f() { ) }\n", "package x\nfoo()\n", "package x\nimport (\n"] {
            assert!(parse(src).is_none(), "{src:?}");
        }
        assert!(parse("package x").is_some());
    }
}

//! Rust のファイルの項目（モジュール・use・パス・型・テスト）を読む。
//! 型とテストは、モジュールの直下のものだけを読む。関数や impl の中のものは読まない。

use std::collections::BTreeSet;

use super::token::{NameAt, Token, TokenKind};

/// ファイルから読んだもの。どの `module` も、ファイルの中の入れ子のモジュールのパス。
#[derive(Debug, Default)]
pub struct RustFile {
    /// ファイルの頭に `#![cfg(test)]` があるか
    pub is_test: bool,
    /// `mod x;`
    pub module_files: Vec<ModuleFile>,
    /// 宣言したモジュール（`mod x;` と `mod x { … }`）：入れ子のパスと名前
    pub declared_modules: BTreeSet<(Vec<String>, String)>,
    pub paths: Vec<PathUse>,
    /// 関数や impl の中の use。依存は paths の path で表すので、ここは起動の判定にだけ使う
    pub local_uses: Vec<PathUse>,
    /// テストのコードの外の型
    pub types: Vec<NameAt>,
    pub tests: Vec<TestFunction>,
}

/// 別のファイルを読み込む宣言（`mod x;`）。
#[derive(Debug)]
pub struct ModuleFile {
    pub module: Vec<String>,
    pub name: String,
    pub line: usize,
    pub is_test: bool,
    /// `#[path = "…"]` の値
    pub path: Option<String>,
}

/// use か、式や型の中のパス。
#[derive(Debug)]
pub struct PathUse {
    pub module: Vec<String>,
    /// 外のクレートから始まるパス（`::a::b`）は、先頭が `::`
    pub segments: Vec<String>,
    /// `use a as b` の b
    pub alias: Option<String>,
    /// `use a::*` か。segments は a まで
    pub is_glob: bool,
    pub line: usize,
    /// `use` か `path`
    pub via: &'static str,
    /// use の文の一部か。関数や impl の中の use では、via が path のものも含む
    pub is_in_use: bool,
    pub is_test: bool,
}

/// `#[test]` か `#[<パス>::test]` の付いた関数。
#[derive(Debug)]
pub struct TestFunction {
    pub module: Vec<String>,
    pub name: String,
    pub line: usize,
    /// 直前のコメントと属性の文字列、関数の中のコメントと文字列
    pub texts: Vec<String>,
}

/// 語の列（コメントを含む）から項目を読む。
pub fn read_items(tokens: &[Token]) -> RustFile {
    let code: Vec<usize> = (0..tokens.len()).filter(|&i| tokens[i].kind != TokenKind::Comment).collect();
    let mut reader = ItemReader {
        code: Code { tokens, code: &code },
        at: 0,
        comments_from: 0,
        blocks: vec![],
        before: BeforeItem::default(),
        boundary_line: 0,
        local_use_end: 0,
        out: RustFile::default(),
    };
    while reader.at < code.len() {
        reader.step();
    }
    reader.out
}

/// コメントを除いた語を、番号で読む。
#[derive(Clone, Copy)]
struct Code<'a> {
    tokens: &'a [Token],
    /// コメントを除いた語の、tokens の中の位置
    code: &'a [usize],
}

impl<'a> Code<'a> {
    fn get(&self, i: usize) -> Option<&'a Token> {
        self.code.get(i).map(|&at| &self.tokens[at])
    }

    fn text(&self, i: usize) -> &'a str {
        self.get(i).map_or("", Token::code_text)
    }

    /// i 番目の識別子と、その行。`r#` は除く。
    fn name(&self, i: usize) -> Option<NameAt> {
        self.get(i).filter(|t| t.is_identifier()).map(|t| NameAt { name: without_raw(&t.text), line: t.line })
    }

    /// i 番目の語の、tokens の中の位置。無ければ最後の語。
    fn index(&self, i: usize) -> usize {
        self.code.get(i).copied().unwrap_or(self.tokens.len().saturating_sub(1))
    }

    /// 本体の `{ … }` か `;` で終わる項目の、最後の語の位置（tokens の中）。
    fn end_of_item(&self, from: usize) -> usize {
        let mut depth = 0i32;
        for i in from..self.code.len() {
            match self.text(i) {
                "(" | "[" => depth += 1,
                ")" | "]" => depth -= 1,
                ";" if depth <= 0 => return self.index(i),
                "{" if depth <= 0 => return self.index(self.closing(i, "{", "}")),
                _ => {}
            }
        }
        self.index(self.code.len())
    }

    /// from の開きかっこに対応する閉じかっこの位置。無ければ終わり。
    fn closing(&self, from: usize, open: &str, close: &str) -> usize {
        let mut depth = 0i32;
        for i in from..self.code.len() {
            if self.text(i) == open {
                depth += 1;
            } else if self.text(i) == close {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
        }
        self.code.len()
    }
}

fn without_raw(name: &str) -> String {
    name.strip_prefix("r#").unwrap_or(name).to_string()
}

/// 開いている `{ … }`。
struct Block {
    /// `mod x { … }` なら、その名前
    module: Option<String>,
    is_test: bool,
}

/// 項目の前に書いた、属性とコメント。
#[derive(Default)]
struct BeforeItem {
    is_cfg_test: bool,
    has_test_attribute: bool,
    path: Option<String>,
    texts: Vec<String>,
    module_name: Option<String>,
}

struct ItemReader<'a> {
    code: Code<'a>,
    at: usize,
    /// まだ読んでいないコメントの始まり（tokens の中の位置）
    comments_from: usize,
    blocks: Vec<Block>,
    before: BeforeItem,
    /// 前の項目が終わった行。その行の残りのコメントは、次の項目のものではない
    boundary_line: usize,
    /// 読んでいる、関数や impl の中の use の文の終わり
    local_use_end: usize,
    out: RustFile,
}

impl ItemReader<'_> {
    fn step(&mut self) {
        let Some(t) = self.code.get(self.at) else { return };
        let at_module_level = self.is_module_level();
        self.comments_before(at_module_level);
        if self.attribute(at_module_level) || self.block_or_end(t, at_module_level) {
            return;
        }
        if !at_module_level && t.is_identifier() && t.text == "use" {
            self.local_use();
        }
        if !(at_module_level && self.item(t)) && !self.path(t) {
            self.at += 1;
        }
    }

    fn is_module_level(&self) -> bool {
        self.blocks.iter().all(|b| b.module.is_some())
    }

    fn module(&self) -> Vec<String> {
        self.blocks.iter().filter_map(|b| b.module.clone()).collect()
    }

    /// 今の場所の項目が、テストのコードか。
    fn is_test(&self) -> bool {
        let in_test = self.blocks.last().map_or(self.out.is_test, |b| b.is_test || self.out.is_test);
        in_test || (self.is_module_level() && self.before.is_cfg_test)
    }

    /// 前の語との間のコメントを集める。
    fn comments_before(&mut self, at_module_level: bool) {
        let index = self.code.index(self.at);
        if at_module_level {
            let skipped = &self.code.tokens[self.comments_from.min(index)..index];
            let comments = skipped.iter().filter(|t| t.kind == TokenKind::Comment && t.line != self.boundary_line);
            self.before.texts.extend(comments.map(|t| t.text.clone()));
        }
        self.comments_from = index + 1;
    }

    /// 項目が終わった。
    fn end_item(&mut self, line: usize) {
        self.before = BeforeItem::default();
        self.boundary_line = line;
    }

    /// 属性 `#[…]` か `#![…]` なら、読んで真を返す。
    fn attribute(&mut self, at_module_level: bool) -> bool {
        let code = self.code;
        let is_inner = code.text(self.at + 1) == "!";
        let open = self.at + 1 + usize::from(is_inner);
        if code.text(self.at) != "#" || code.text(open) != "[" {
            return false;
        }
        let end = code.closing(open, "[", "]");
        if at_module_level {
            let body: Vec<&Token> = (open + 1..end).filter_map(|i| code.get(i)).collect();
            if is_inner {
                self.inner_attribute(&body);
            } else {
                self.outer_attribute(&body);
            }
            self.before.texts.extend(body.iter().filter(|t| t.kind == TokenKind::String).map(|t| t.text.clone()));
            let all = &code.tokens[code.index(self.at)..=code.index(end)];
            self.before.texts.extend(all.iter().filter(|t| t.kind == TokenKind::Comment).map(|t| t.text.clone()));
        }
        self.comments_from = code.index(end) + 1;
        self.at = end + 1;
        true
    }

    fn inner_attribute(&mut self, body: &[&Token]) {
        if is_cfg_test(body) {
            match self.blocks.last_mut() {
                Some(block) => block.is_test = true,
                None => self.out.is_test = true,
            }
        }
    }

    fn outer_attribute(&mut self, body: &[&Token]) {
        self.before.is_cfg_test |= is_cfg_test(body);
        self.before.has_test_attribute |= is_test_attribute(body);
        if let [name, equal, value, ..] = body
            && (name.text.as_str(), equal.text.as_str(), value.kind) == ("path", "=", TokenKind::String)
        {
            self.before.path = Some(value.text.clone());
        }
    }

    /// `{`・`}` と、モジュールの直下の `;`。読んだら真を返す。
    fn block_or_end(&mut self, t: &Token, at_module_level: bool) -> bool {
        match t.code_text() {
            "{" => {
                let is_test = self.is_test();
                let module = if at_module_level { self.before.module_name.take() } else { None };
                self.blocks.push(Block { module, is_test });
                if at_module_level {
                    self.end_item(t.line);
                }
            }
            "}" => {
                self.blocks.pop();
                if self.is_module_level() {
                    self.end_item(t.line);
                }
            }
            ";" if at_module_level => self.end_item(t.line),
            _ => return false,
        }
        self.at += 1;
        true
    }

    /// モジュールの直下の項目の始まりなら、読んで真を返す。
    fn item(&mut self, t: &Token) -> bool {
        if !t.is_identifier() {
            return false;
        }
        if t.text == "use" {
            self.use_statement();
            return true;
        }
        let Some(name) = self.code.name(self.at + 1) else { return false };
        let after = self.code.text(self.at + 2);
        match t.text.as_str() {
            "mod" => self.module_declaration(name, after == ";"),
            "struct" | "enum" | "trait" => self.type_declaration(name, true),
            "union" => self.type_declaration(name, matches!(after, "{" | "<")),
            "type" => self.type_declaration(name, matches!(after, "=" | "<")),
            "fn" => self.function(name),
            _ => return false,
        }
        self.at += 2;
        true
    }

    fn module_declaration(&mut self, NameAt { name, line }: NameAt, is_file: bool) {
        let module = self.module();
        self.out.declared_modules.insert((module.clone(), name.clone()));
        if is_file {
            let (is_test, path) = (self.is_test(), self.before.path.take());
            self.out.module_files.push(ModuleFile { module, name, line, is_test, path });
        } else {
            self.before.module_name = Some(name);
        }
    }

    fn type_declaration(&mut self, name: NameAt, is_declaration: bool) {
        if is_declaration && !self.is_test() {
            self.out.types.push(name);
        }
    }

    fn function(&mut self, NameAt { name, line }: NameAt) {
        if !std::mem::take(&mut self.before.has_test_attribute) {
            return;
        }
        let whole = &self.code.tokens[self.code.index(self.at)..=self.code.end_of_item(self.at + 2)];
        let inside = whole.iter().filter(|t| matches!(t.kind, TokenKind::Comment | TokenKind::String)).map(|t| t.text.clone());
        let texts = self.before.texts.iter().cloned().chain(inside).collect();
        self.out.tests.push(TestFunction { module: self.module(), name, line, texts });
    }

    /// 今の use の文が読み込むものと、use の木の次の位置。
    fn uses(&self) -> (Vec<PathUse>, usize) {
        let mut leaves = vec![];
        let end = use_tree(self.code, self.at + 1, vec![], &mut leaves);
        let (module, is_test) = (self.module(), self.is_test());
        let uses = leaves.into_iter().map(|leaf| PathUse {
            module: module.clone(),
            segments: leaf.segments,
            alias: leaf.alias,
            is_glob: leaf.is_glob,
            line: leaf.line,
            via: "use",
            is_in_use: true,
            is_test,
        });
        (uses.collect(), end)
    }

    /// 関数や impl の中の use。位置は進めず、中のパスは今までどおり path が読む。
    fn local_use(&mut self) {
        let (uses, end) = self.uses();
        self.out.local_uses.extend(uses);
        self.local_use_end = end;
    }

    fn use_statement(&mut self) {
        let (uses, mut end) = self.uses();
        self.out.paths.extend(uses);
        while end < self.code.code.len() && !matches!(self.code.text(end), ";" | "}") {
            end += 1;
        }
        self.comments_from = self.code.index(end - 1) + 1;
        self.at = end;
    }

    /// 式や型の中のパス（`crate::a::f()` など）なら、読んで真を返す。`pub(in crate::a)` は読まない。
    fn path(&mut self, t: &Token) -> bool {
        let code = self.code;
        let before = |n: usize| self.at.checked_sub(n).map_or("", |i| code.text(i));
        let is_visibility = before(1) == "in" && before(2) == "(";
        // `::std::process::Command` の先頭の `::`。`<T as X>::y` や `a::b` の続きではない
        let is_arrow = before(2) == ">" && matches!(before(3), "=" | "-");
        let follows_name = (before(2) == ">" && !is_arrow) || (self.at >= 2 && code.name(self.at - 2).is_some() && before(2) != "return");
        let is_absolute = before(1) == "::" && !follows_name;
        let is_continued = before(1) == "." || (before(1) == "::" && !is_absolute);
        if !t.is_identifier() || code.text(self.at + 1) != "::" || is_continued || is_visibility {
            return false;
        }
        let mut segments = if is_absolute { vec!["::".to_string()] } else { vec![] };
        segments.push(without_raw(&t.text));
        let mut line = t.line;
        let mut next = self.at + 1;
        while code.text(next) == "::"
            && let Some(name) = code.name(next + 1)
        {
            segments.push(name.name);
            line = name.line;
            next += 2;
        }
        self.out.paths.push(PathUse {
            module: self.module(),
            segments,
            alias: None,
            is_glob: false,
            line,
            via: "path",
            is_in_use: self.at < self.local_use_end,
            is_test: self.is_test(),
        });
        self.comments_from = code.index(next - 1) + 1;
        self.at = next;
        true
    }
}

/// `cfg(test)`・`cfg(all(test, …))` など。`not` を含むものは、テストだけのコードとは限らない。
fn is_cfg_test(body: &[&Token]) -> bool {
    let is_cfg = body.first().is_some_and(|t| t.text == "cfg");
    is_cfg && body.iter().any(|t| t.is_identifier() && t.text == "test") && !body.iter().any(|t| t.text == "not")
}

/// `test`・`tokio::test`・`tokio::test(…)`。
fn is_test_attribute(body: &[&Token]) -> bool {
    let path: Vec<&str> = body.iter().map(|t| t.text.as_str()).take_while(|text| *text != "(").collect();
    path.last() == Some(&"test") && path.iter().enumerate().all(|(i, text)| (i % 2 == 1) == (*text == "::"))
}

/// use の木の端のパス。
struct UseLeaf {
    segments: Vec<String>,
    alias: Option<String>,
    is_glob: bool,
    line: usize,
}

/// use の木（`a::b::{c, d::e as f, *}`）を、端のパスに分ける。読み終えた次の位置を返す。
fn use_tree(code: Code, mut at: usize, mut segments: Vec<String>, leaves: &mut Vec<UseLeaf>) -> usize {
    if code.text(at) == "::" {
        if segments.is_empty() {
            segments.push("::".to_string());
        }
        at += 1;
    }
    while let Some(name) = code.name(at) {
        segments.push(name.name);
        at += 1;
        if code.text(at) != "::" {
            let is_renamed = code.text(at) == "as";
            let alias = if is_renamed { code.name(at + 1).map(|n| n.name) } else { None };
            leaves.push(UseLeaf { segments, alias, is_glob: false, line: name.line });
            return if is_renamed { at + 2 } else { at };
        }
        at += 1;
    }
    match code.get(at) {
        Some(t) if t.text == "*" => {
            leaves.push(UseLeaf { segments, alias: None, is_glob: true, line: t.line });
            at + 1
        }
        Some(t) if t.text == "{" => use_group(code, at + 1, &segments, leaves),
        _ => at,
    }
}

/// `{ … }` の中の、`,` で並べた木。
fn use_group(code: Code, mut at: usize, segments: &[String], leaves: &mut Vec<UseLeaf>) -> usize {
    loop {
        match code.text(at) {
            "}" => return at + 1,
            "," => at += 1,
            "" | ";" => return at,
            _ => at = use_tree(code, at, segments.to_vec(), leaves).max(at + 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observation::domain::reading::rust_lexer::lex;

    #[test]
    fn use_trees() {
        let file = read_items(&lex("use crate::a::{self, b::C, d::{e as f, *}};\nuse ::ext::x;\n"));
        let got: Vec<String> = file.paths.iter().map(|p| format!("{}@{}", p.segments.join("::"), p.line)).collect();
        assert_eq!(got, ["crate::a::self@1", "crate::a::b::C@1", "crate::a::d::e@1", "crate::a::d@1", "::::ext::x@2"]);
    }

    /// 文字列や文字の中のかっこは、ブロックとして数えない。
    #[test]
    fn strings_do_not_open_blocks() {
        let src = "fn f() { let _ = '{'; \"{\" }\nconst S: &str = \"#[test]\";\n#[cfg(test)]\nmod tests {\n    use crate::x::Y;\n    #[test]\n    fn t() {}\n}\nstruct After;\n";
        let file = read_items(&lex(src));
        assert_eq!(file.paths.iter().map(|p| (p.via, p.is_test)).collect::<Vec<_>>(), [("use", true)]);
        assert_eq!(file.tests.iter().map(|t| (t.module.join("::"), t.name.as_str())).collect::<Vec<_>>(), [("tests".to_string(), "t")]);
        assert_eq!(file.types, [NameAt { name: "After".into(), line: 9 }]);
    }

    #[test]
    fn unfinished_input_ends() {
        for src in ["use", "use a::{", "use a::{b", "#[", "#[test] fn f(", "mod", "mod a", "mod a {", "a::", "#[path = \"x\"] mod b", "use ::", "}", "fn f() { a::b"] {
            read_items(&lex(src));
        }
    }
}

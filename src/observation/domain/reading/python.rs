//! Python のコード解析。モジュールはファイル。依存は、import・from … import・import_module(…) から読む。

use std::collections::BTreeSet;

use super::collector::{FactCollector, SourceFile, TypeDeclaration};
use super::python_lexer::lex;
use super::token::{Token, TokenKind, dotted_name, is_identifier_at, text_at, without_comments};
use super::{CodeReading, ReadingInput, folder_of, join_path, members, processes};
use crate::foundation::domain::path::base;
use crate::observation::domain::acceptance_id::TestedIds;
use crate::observation::domain::code_scope::CodePlace;

/// 検査範囲の Python のファイルを読む。
pub fn read(input: &ReadingInput) -> CodeReading {
    let mut out = FactCollector::new(input, "python");
    let modules = PythonModules::of(input.scope.files());
    for path in out.paths_with(&[".py"]) {
        let Some((file, src)) = out.read_text(path) else { continue };
        let tokens = lex(&src);
        let is_test = is_test_file(path);
        match input.scope.place_of(path) {
            None if is_test => tests(&mut out, &file, &tokens),
            None => out.count_unmapped(path),
            Some(place) => {
                let name = base(path);
                if !out.module(path, &place, name.strip_suffix(".py").unwrap_or(name), &file) {
                    continue;
                }
                if is_test {
                    tests(&mut out, &file, &tokens);
                } else {
                    let code = without_comments(&tokens);
                    ModuleReading { out: &mut out, modules: &modules, file: &file, code: &code }.read(&src, &place);
                }
            }
        }
    }
    out.finish("python")
}

/// モジュールの名前から、検査範囲のファイルを探す。
struct PythonModules<'a> {
    files: BTreeSet<&'a str>,
    /// 絶対の名前を探し始めるフォルダー：ルートと、検査範囲のファイルの最初のフォルダー
    roots: Vec<&'a str>,
}

impl<'a> PythonModules<'a> {
    fn of(files: &'a [String]) -> PythonModules<'a> {
        let mut roots = vec![""];
        for (root, _) in files.iter().filter_map(|f| f.split_once('/')) {
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
        PythonModules { files: files.iter().map(String::as_str).collect(), roots }
    }

    /// from のファイルに書いた名前（先頭の `.` は相対）のファイル。無ければ外のパッケージ。
    fn find(&self, from: &str, name: &str) -> Option<String> {
        let rest = name.trim_start_matches('.');
        let dots = name.len() - rest.len();
        let rest = rest.replace('.', "/");
        if dots == 0 {
            return self.roots.iter().find_map(|root| self.file(root, &rest));
        }
        let folder = (1..dots).fold(folder_of(from), |folder, _| folder_of(&folder));
        self.file(&folder, &rest)
    }

    fn file(&self, folder: &str, rest: &str) -> Option<String> {
        let path = if rest.is_empty() { folder.to_string() } else { join_path(&[folder, rest]) };
        [format!("{path}.py"), format!("{path}/__init__.py")].into_iter().find(|c| self.files.contains(c.as_str()))
    }
}

/// テストではない 1 つのファイルの読み取り。
struct ModuleReading<'r, 'a> {
    out: &'r mut FactCollector<'a>,
    modules: &'r PythonModules<'a>,
    file: &'r SourceFile,
    code: &'r [Token],
}

impl ModuleReading<'_, '_> {
    fn read(&mut self, src: &str, place: &CodePlace) {
        let code = self.code;
        for (i, t) in code.iter().enumerate().filter(|(_, t)| t.is_identifier()) {
            let starts_statement = i == 0 || code[i - 1].kind == TokenKind::Newline || code[i - 1].is_symbol(":");
            match t.text.as_str() {
                "class" if starts_statement && is_identifier_at(code, i + 1) => {
                    let name = &code[i + 1];
                    let declared = TypeDeclaration { name: &name.text, line: name.line, members: members::python::read(src, name.line) };
                    self.out.type_declared(&self.file.path, place, self.file, declared);
                }
                "import" if starts_statement => self.import(i),
                "from" if starts_statement => self.read_from_import(i),
                "import_module" | "__import__" if text_at(code, i + 1) == "(" => self.dynamic_import(i),
                _ => {}
            }
        }
        let starts = processes::python(code, |module| self.modules.find(&self.file.path, module).is_some());
        self.out.runs_processes(&self.file.path, self.file, starts);
    }

    /// 文の終わりの位置。
    fn end_of_statement(&self, from: usize) -> usize {
        self.code.iter().skip(from).position(|t| t.kind == TokenKind::Newline).map_or(self.code.len(), |n| from + n)
    }

    /// name の行き先があれば依存にし、真を返す。
    fn depends_on(&mut self, name: &str, line: usize) -> bool {
        let target = self.modules.find(&self.file.path, name);
        if let Some(target) = &target {
            self.out.depends_on(&self.file.path, target, self.file, line, vec![]);
        }
        target.is_some()
    }

    /// `import a.b as c, d`。
    fn import(&mut self, at: usize) {
        let end = self.end_of_statement(at + 1);
        for part in self.code[at + 1..end].split(|t| t.text == ",") {
            let (name, _) = dotted_name(part, 0);
            if !name.is_empty() {
                self.depends_on(&name, self.code[at].line);
            }
        }
    }

    /// `from .a.b import c, d`。名前はモジュールのこともあるので、先に `.a.b.c` を探し、1 つも無ければ `.a.b` にする。
    fn read_from_import(&mut self, at: usize) {
        let (code, line) = (self.code, self.code[at].line);
        let dots = code[at + 1..].iter().take_while(|t| t.text == ".").count();
        let module_at = at + 1 + dots;
        // `from . import x` の import は、モジュールの名前ではない
        let (module, next) = if text_at(code, module_at) == "import" { (String::new(), module_at) } else { dotted_name(code, module_at) };
        if text_at(code, next) != "import" {
            return;
        }
        let package = format!("{}{module}", ".".repeat(dots));
        let separator = if module.is_empty() { "" } else { "." };
        let mut found = false;
        for i in next + 1..self.end_of_statement(next + 1) {
            let is_name = code[i].is_identifier() && code[i].text != "as" && matches!(code[i - 1].text.as_str(), "import" | "," | "(");
            if is_name {
                found |= self.depends_on(&format!("{package}{separator}{}", code[i].text), line);
            }
        }
        if !found {
            self.depends_on(&package, line);
        }
    }

    /// `import_module("a.b")`・`__import__("a.b")`。引数が 1 つの文字列でなければ、行き先は決まらない。
    fn dynamic_import(&mut self, at: usize) {
        let (function, line) = (&self.code[at].text, self.code[at].line);
        match self.code.get(at + 2) {
            None => {}
            Some(t) if t.kind == TokenKind::String && text_at(self.code, at + 3) == ")" => _ = self.depends_on(&t.text, line),
            Some(_) => self.out.undecided_target(format!("{}:{line} の {function}", self.file.path)),
        }
    }
}

fn is_test_file(path: &str) -> bool {
    let name = base(path);
    name.starts_with("test_") || name.ends_with("_test.py") || name == "tests.py"
}

/// from からあとの、かっこの外で条件に合う語の位置。無ければ終わり。
fn outside_brackets(tokens: &[Token], from: usize, condition: impl Fn(&Token) -> bool) -> usize {
    let mut depth = 0i32;
    for (i, t) in tokens.iter().enumerate().skip(from) {
        if depth == 0 && condition(t) {
            return i;
        }
        match if t.kind == TokenKind::Symbol { t.text.as_str() } else { "" } {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            _ => {}
        }
    }
    tokens.len()
}

/// 名前が test で始まる関数と、受入基準の ID。
/// ID は、関数の名前、直前のコメント（デコレーターの中を含む）、docstring から集める。
fn tests(out: &mut FactCollector, file: &SourceFile, tokens: &[Token]) {
    let mut texts: Vec<&str> = vec![];
    // 直前の（コメントでも改行でもない）語の行
    let mut last_line = 0;
    let mut i = 0;
    while let Some(t) = tokens.get(i) {
        match t.kind {
            TokenKind::Newline => {}
            // 行末のコメントは、その行のもので、次のテストのものではない
            TokenKind::Comment if t.line == last_line => {}
            TokenKind::Comment => texts.push(&t.text),
            TokenKind::Symbol if t.text == "@" && (i == 0 || t.line != last_line) => {
                let end = outside_brackets(tokens, i, |t| t.kind == TokenKind::Newline);
                texts.extend(tokens[i..end].iter().filter(|t| t.kind == TokenKind::Comment).map(|t| t.text.as_str()));
                i = end;
                continue;
            }
            TokenKind::Identifier if t.text == "async" => {}
            TokenKind::Identifier if t.text == "def" && is_identifier_at(tokens, i + 1) && tokens[i + 1].text.starts_with("test") => {
                let name = &tokens[i + 1];
                texts.extend(docstring(tokens, i + 2));
                let ids = TestedIds::in_texts(&texts).with_name(&name.text);
                out.tested(&ids, &name.text, file, name.line);
                texts.clear();
            }
            _ => texts.clear(),
        }
        if !matches!(t.kind, TokenKind::Comment | TokenKind::Newline) {
            last_line = t.line;
        }
        i += 1;
    }
}

/// 関数の頭の `:` の後の、最初の語が文字列なら、その中身。
fn docstring(tokens: &[Token], after_name: usize) -> Option<&str> {
    let colon = outside_brackets(tokens, after_name, |t| t.is_symbol(":"));
    let first = tokens.iter().skip(colon + 1).find(|t| !matches!(t.kind, TokenKind::Newline | TokenKind::Comment))?;
    (first.kind == TokenKind::String).then_some(first.text.as_str())
}

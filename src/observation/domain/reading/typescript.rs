//! TypeScript と Vue のコード解析。モジュールはファイル。
//! 依存は、import・export … from・require(…)・import(…) から読む。

use std::sync::LazyLock;

use regex::Regex;

use super::c_lexer::{Syntax, lex};
use super::collector::{FactCollector, SourceFile, TypeDeclaration};
use super::token::{Token, TokenKind, is_identifier_at, text_at, without_comments};
use super::typescript_modules::{EXTENSIONS, ModuleResolver, Resolved, TsConfig};
use super::typescript_tests::{self, is_test_file};
use super::{CodeReading, ReadingInput, members, processes};
use crate::foundation::domain::path::base;
use crate::observation::domain::code_scope::CodePlace;

/// 検査範囲の TypeScript と Vue のファイルを読む。
pub fn read(input: &ReadingInput) -> CodeReading {
    let mut out = FactCollector::new(input, "typescript");
    let config = config(&mut out, input);
    let resolver = ModuleResolver { files: input.scope.files().iter().map(String::as_str).collect(), config };
    for path in out.paths_with(&[&EXTENSIONS[..], &[".vue"]].concat()) {
        let Some((file, text)) = out.read_text(path) else { continue };
        let tokens = lex(&if path.ends_with(".vue") { only_scripts(&text) } else { text }, Syntax::TypeScript);
        let is_test = is_test_file(path);
        match input.scope.place_of(path) {
            None if is_test => typescript_tests::read(&mut out, &file, &tokens),
            None => out.count_unmapped(path),
            Some(place) => {
                if !out.module(path, &place, base(path), &file) {
                    continue;
                }
                if is_test {
                    typescript_tests::read(&mut out, &file, &tokens);
                } else {
                    let code = without_comments(&tokens);
                    ModuleReading { out: &mut out, resolver: &resolver, file: &file, code: &code }.read(&place);
                }
            }
        }
    }
    out.finish("typescript")
}

/// tsconfig.json。無ければ None。読めなければ、未観測にして None。
fn config(out: &mut FactCollector, input: &ReadingInput) -> Option<TsConfig> {
    let path = if input.reader.tsconfig.is_empty() { "tsconfig.json" } else { &input.reader.tsconfig };
    let bytes = input.sources.read(path)?;
    let config = TsConfig::parse(path, &String::from_utf8_lossy(&bytes));
    if config.is_none() {
        out.unobserved(path, "tsconfig.json を読めない（パスの別名を解決できない）");
    }
    config
}

static VUE_SCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<script\b[^>]*>(.*?)</script>").expect("正規表現は正しい"));

/// Vue のファイルの `<script>` の中だけを残し、ほかを空白にする。行の番号は変えない。
fn only_scripts(src: &str) -> String {
    let blank = |text: &str| text.bytes().map(|b| if b == b'\n' { '\n' } else { ' ' }).collect::<String>();
    let mut out = String::new();
    let mut end = 0;
    for script in VUE_SCRIPT.captures_iter(src).filter_map(|c| c.get(1)) {
        out.push_str(&blank(&src[end..script.start()]));
        out.push_str(script.as_str());
        end = script.end();
    }
    out + &blank(&src[end..])
}

/// テストではない 1 つのファイルの読み取り。
struct ModuleReading<'r, 'a> {
    out: &'r mut FactCollector<'a>,
    resolver: &'r ModuleResolver<'a>,
    file: &'r SourceFile,
    code: &'r [Token],
}

impl ModuleReading<'_, '_> {
    fn read(&mut self, place: &CodePlace) {
        let code = self.code;
        for (i, t) in code.iter().enumerate() {
            if !t.is_identifier() || (i > 0 && code[i - 1].text == ".") {
                continue;
            }
            let called = text_at(code, i + 1) == "(";
            match t.text.as_str() {
                "class" | "interface" | "enum" => self.type_declaration(i + 1, place),
                "type" if matches!(text_at(code, i + 2), "=" | "<") => self.type_declaration(i + 1, place),
                "import" if called => self.call(i, "import(…)"),
                "require" if called && i + 2 < code.len() => self.call(i, "require"),
                "import" | "export" => self.statement(i),
                _ => {}
            }
        }
        self.out.runs_processes(&self.file.path, self.file, processes::typescript(code));
    }

    fn type_declaration(&mut self, name_at: usize, place: &CodePlace) {
        let Some(name) = self.code.get(name_at).filter(|t| t.is_identifier()) else { return };
        let members = members::typescript::read(self.code, &name.text, name.line);
        self.out.type_declared(&self.file.path, place, self.file, TypeDeclaration { name: &name.text, line: name.line, members });
    }

    /// `import … from 'x'`・`import 'x'`・`export … from 'x'`。文の終わりか、次の import・export までを調べる。
    fn statement(&mut self, at: usize) {
        for i in at + 1..self.code.len() {
            let t = &self.code[i];
            let starts_next = i > at + 1 && is_identifier_at(self.code, i) && matches!(t.text.as_str(), "import" | "export");
            if t.text == ";" || (starts_next && self.code[i - 1].text != ".") {
                return;
            }
            if t.kind == TokenKind::String && (i == at + 1 || self.code[i - 1].text == "from") {
                return self.depends_on(t);
            }
        }
    }

    /// `require('x')`・`import('x')`。引数が 1 つの文字列でなければ、行き先は決まらない。
    fn call(&mut self, at: usize, form: &str) {
        match self.code.get(at + 2) {
            Some(t) if t.kind == TokenKind::String && text_at(self.code, at + 3) == ")" => self.depends_on(t),
            _ => self.out.undecided_target(format!("{}:{} の {form}", self.file.path, self.code[at].line)),
        }
    }

    fn depends_on(&mut self, specifier: &Token) {
        let path = &self.file.path;
        match self.resolver.resolve(path, &specifier.text) {
            Resolved::File(target) => self.out.depends_on(path, &target, self.file, specifier.line, vec![]),
            Resolved::External => {}
            Resolved::Unknown(reason) => self.out.unobserved(format!("{path}:{} の import {}", specifier.line, specifier.text), reason),
        }
    }
}

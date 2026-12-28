//! Java のコード解析。モジュールはパッケージのフォルダー。
//! 依存は、import と、extends・implements に完全な名前（`a.b.C`）で書いた型から読む。
//! 単純な名前で書いた型は、同じパッケージか import した型なので、import から読む。
//! `import static a.B.*;` と、入れ子の型の `import a.B.C;` は、行き先を見つけられず、依存にしない（0.9.19 と同じ）。

use std::collections::{BTreeMap, BTreeSet};

use super::c_lexer::{Syntax, lex};
use super::collector::{FactCollector, SourceFile, TypeDeclaration};
use super::token::{Token, TokenKind, dotted_name, is_identifier_at, text_at, without_comments};
use super::{CodeReading, ReadingInput, members, processes};
use crate::foundation::domain::path::{base, dir};
use crate::observation::domain::acceptance_id::TestedIds;
use crate::observation::domain::code_scope::CodePlace;

const TYPE_KEYWORDS: [&str; 4] = ["class", "interface", "enum", "record"];

/// 検査範囲の Java のファイルを読む。
pub fn read(input: &ReadingInput) -> CodeReading {
    let mut out = FactCollector::new(input, "java");
    let mut files = vec![];
    for path in out.paths_with(&[".java"]) {
        if let Some((file, text)) = out.read_text(path) {
            files.push(JavaFile::parse(file, &text));
        }
    }
    let folders = Folders::of(&files);
    for java in &files {
        let is_test = is_test_file(&java.file.path);
        match input.scope.place_of(&java.file.path) {
            None if is_test => tests(&mut out, java),
            None => out.count_unmapped(&java.file.path),
            Some(place) => {
                if !out.module(&dir(&java.file.path), &place, &java.package, &java.file) {
                    continue;
                }
                if is_test {
                    tests(&mut out, java);
                } else {
                    declarations(&mut out, java, &place, &folders);
                }
            }
        }
    }
    out.finish("java")
}

/// 名前で指した、パッケージか型。
struct Reference {
    name: String,
    /// `import a.b.*` のように、パッケージの全体を指すか
    is_package: bool,
    line: usize,
}

struct JavaFile {
    file: SourceFile,
    /// コメントを含む語
    tokens: Vec<Token>,
    /// コメントを除いた語
    code: Vec<Token>,
    package: String,
    types: Vec<String>,
    /// import と、継承・実装した型
    references: Vec<Reference>,
}

impl JavaFile {
    fn parse(file: SourceFile, src: &str) -> JavaFile {
        let tokens = lex(src, Syntax::Java);
        let code = without_comments(&tokens);
        let mut java = JavaFile { file, tokens, code: vec![], package: String::new(), types: vec![], references: vec![] };
        let mut supertypes = vec![];
        let mut i = 0;
        while i < code.len() {
            let before = i.checked_sub(1).map_or("", |b| text_at(&code, b));
            match code[i].text.as_str() {
                _ if !code[i].is_identifier() => {}
                "package" if before != "." => {
                    let (name, end) = dotted_name(&code, i + 1);
                    if java.package.is_empty() {
                        java.package = name;
                    }
                    i = end;
                }
                "import" if before != "." => {
                    let (reference, end) = import(&code, i);
                    java.references.extend(reference);
                    i = end;
                }
                "extends" | "implements" => supertypes.extend(qualified_supertypes(&code, i + 1)),
                // `Foo.class` と、注釈の宣言 `@interface` は型の宣言ではない
                word if TYPE_KEYWORDS.contains(&word) && !matches!(before, "." | "@") && is_identifier_at(&code, i + 1) => {
                    java.types.push(code[i + 1].text.clone());
                }
                _ => {}
            }
            i += 1;
        }
        java.references.extend(supertypes);
        java.code = code;
        java
    }

    /// 型の名前のある行。同じ名前の型が 2 つあれば、初めのほう。
    fn line_of_type(&self, name: &str) -> usize {
        let is_declaration = |w: &&[Token]| w[1].text == name && w[0].is_identifier() && TYPE_KEYWORDS.contains(&w[0].text.as_str());
        self.code.windows(2).find(is_declaration).map_or(1, |w| w[1].line)
    }
}

/// at の `import` が指すものと、読み終えた次の位置。static import の最後の名前はメンバーなので、除いて型にする。
fn import(code: &[Token], at: usize) -> (Option<Reference>, usize) {
    let is_static = text_at(code, at + 1) == "static";
    let (mut name, mut end) = dotted_name(code, at + 1 + usize::from(is_static));
    let is_package = text_at(code, end) == "." && text_at(code, end + 1) == "*";
    if is_package {
        end += 2;
    } else if let Some((owner, _)) = name.rsplit_once('.').filter(|_| is_static) {
        name = owner.to_string();
    }
    let reference = (!name.is_empty()).then(|| Reference { name, is_package, line: code[at].line });
    (reference, end)
}

/// `extends`・`implements` の後に並ぶ型のうち、完全な名前で書いたもの。
fn qualified_supertypes(code: &[Token], mut i: usize) -> Vec<Reference> {
    let mut out = vec![];
    loop {
        let (name, end) = dotted_name(code, i);
        if name.is_empty() {
            return out;
        }
        if name.contains('.') {
            out.push(Reference { name, is_package: false, line: code[i].line });
        }
        let next = after_type_arguments(code, end);
        if text_at(code, next) != "," {
            return out;
        }
        i = next + 1;
    }
}

fn after_type_arguments(code: &[Token], at: usize) -> usize {
    if text_at(code, at) != "<" {
        return at;
    }
    let mut depth = 0i32;
    for (i, t) in code.iter().enumerate().skip(at) {
        match t.text.as_str() {
            "<" => depth += 1,
            ">" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return i + 1;
        }
    }
    code.len()
}

/// パッケージと型の名前から、フォルダーを引く表。
#[derive(Default)]
struct Folders {
    of_type: BTreeMap<String, String>,
    of_package: BTreeMap<String, String>,
}

impl Folders {
    fn of(files: &[JavaFile]) -> Folders {
        let mut out = Folders::default();
        for java in files.iter().filter(|j| !j.package.is_empty()) {
            let folder = dir(&java.file.path);
            out.of_package.entry(java.package.clone()).or_insert_with(|| folder.clone());
            let file_name = base(&java.file.path);
            let file_name = file_name.strip_suffix(".java").unwrap_or(file_name);
            for name in java.types.iter().map(String::as_str).chain([file_name]) {
                out.of_type.insert(format!("{}.{name}", java.package), folder.clone());
            }
        }
        out
    }

    fn find(&self, reference: &Reference) -> Option<&String> {
        let folders = if reference.is_package { &self.of_package } else { &self.of_type };
        folders.get(&reference.name).filter(|folder| !folder.is_empty())
    }
}

fn declarations(out: &mut FactCollector, java: &JavaFile, place: &CodePlace, folders: &Folders) {
    let module = dir(&java.file.path);
    for name in &java.types {
        let line = java.line_of_type(name);
        let members = members::java::read(&java.code, name, line);
        out.type_declared(&module, place, &java.file, TypeDeclaration { name, line, members });
    }
    for reference in &java.references {
        if let Some(target) = folders.find(reference) {
            out.depends_on(&module, target, &java.file, reference.line, vec![]);
        }
    }
    let has_own = |name: &str| java.types.iter().any(|t| t == name) || folders.of_type.contains_key(&format!("{}.{name}", java.package));
    out.runs_processes(&module, &java.file, processes::java(&java.code, has_own));
    let bindings = runtime_bindings(&java.code);
    if !bindings.is_empty() {
        let bindings: Vec<String> = bindings.into_iter().collect();
        let reason = format!("リフレクションや DI（{}）で、接続するモジュールがソースから決まらない", bindings.join("・"));
        out.unobserved(format!("{} の実行時の結び付き", java.file.path), reason);
    }
}

/// 接続する先がソースから決まらない書き方。
fn runtime_bindings(code: &[Token]) -> BTreeSet<String> {
    let binding = |w: &[Token]| match (w[0].text.as_str(), w[1].text.as_str(), w[2].text.as_str()) {
        ("Class", ".", "forName") => Some("Class.forName".to_string()),
        ("@", name @ ("Autowired" | "Inject" | "Resource"), _) => Some(format!("@{name}")),
        _ => None,
    };
    code.windows(3).filter_map(binding).collect()
}

fn is_test_file(path: &str) -> bool {
    let in_test_folder = path.starts_with("src/test/") || path.contains("/src/test/");
    in_test_folder || ["Test.java", "Tests.java", "IT.java"].iter().any(|end| base(path).ends_with(end))
}

/// 名前が Test で終わる注釈の付いたメソッドと、受入基準の ID。
/// ID は、メソッドの名前、注釈の文字列（@DisplayName など）、直前のコメントから集める。
fn tests(out: &mut FactCollector, java: &JavaFile) {
    let tokens = &java.tokens;
    // 前の文の終わりからの、コメントと注釈の文字列
    let mut texts: Vec<&str> = vec![];
    let mut has_test_annotation = false;
    let mut i = 0;
    while i < tokens.len() {
        let t = &tokens[i];
        if t.kind == TokenKind::Comment {
            if !ends_statement_on_line(&tokens[..i], t.line) {
                texts.push(&t.text);
            }
        } else if t.is_symbol(";") || t.is_symbol("{") || t.is_symbol("}") {
            texts.clear();
            has_test_annotation = false;
        } else if t.is_symbol("@") && i + 1 < tokens.len() {
            let name_at = annotation_name(tokens, i + 1);
            has_test_annotation |= tokens[name_at].text.ends_with("Test");
            i = name_at;
            if text_at(tokens, name_at + 1) == "(" {
                i = closing_parenthesis(tokens, name_at + 1);
                texts.extend(tokens[name_at + 1..i].iter().filter(|t| t.kind == TokenKind::String).map(|t| t.text.as_str()));
            }
        } else if has_test_annotation && t.is_identifier() && text_at(tokens, i + 1) == "(" {
            let ids = TestedIds::in_texts(&texts).with_name(&t.text);
            out.tested(&ids, &t.text, &java.file, t.line);
            texts.clear();
            has_test_annotation = false;
        }
        i += 1;
    }
}

/// 直前の語が、line の行で文を終えているか。その行のコメントは、次のテストのものではない。
fn ends_statement_on_line(before: &[Token], line: usize) -> bool {
    let last = before.iter().rev().find(|t| t.kind != TokenKind::Comment);
    last.is_some_and(|t| t.line == line && matches!(t.text.as_str(), ";" | "{" | "}"))
}

/// 注釈の名前の位置。パッケージから書いた注釈（`@org.junit.jupiter.api.Test`）は、最後の語。
fn annotation_name(tokens: &[Token], mut i: usize) -> usize {
    while text_at(tokens, i + 1) == "." && is_identifier_at(tokens, i + 2) {
        i += 2;
    }
    i
}

/// open の `(` に対応する `)` の位置。無ければ終わり。
fn closing_parenthesis(tokens: &[Token], open: usize) -> usize {
    let mut depth = 0i32;
    for (i, t) in tokens.iter().enumerate().skip(open) {
        match t.text.as_str() {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return i;
        }
    }
    tokens.len()
}

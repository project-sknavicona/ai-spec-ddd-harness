//! Rust のコード解析。モジュールはファイル。
//!
//! - 依存は、use（via=use）と、式や型の中のパス（via=path）を、行き先のファイルに直したもの。
//! - `mod x;` は、親のモジュールが必ず書く宣言なので、依存にしない。読み込む先が無ければ未観測にする。
//! - `#[cfg(test)]` の中と、テストのファイルは、テストだけを読み、依存と型を読まない。
//! - Rust ではテストを同じファイルに書くので、コンテキストに対応しないファイルのテストも読む。

use std::collections::BTreeSet;

use super::collector::{FactCollector, SourceFile, TypeDeclaration};
use super::rust_crates::{CratePlace, Crates, Resolved};
use super::rust_items::{RustFile, TestFunction, read_items};
use super::rust_lexer::lex;
use super::token::{Token, without_comments};
use super::{CodeReading, ReadingInput, members, processes};
use crate::foundation::domain::json::JsonValue;
use crate::foundation::domain::path::base;
use crate::observation::domain::acceptance_id::TestedIds;
use crate::observation::domain::code_scope::CodePlace;

struct RustSource {
    file: SourceFile,
    /// コメントを除いた語
    code: Vec<Token>,
    items: RustFile,
    place: CratePlace,
}

/// 検査範囲の Rust のファイルを読む。
pub fn read(input: &ReadingInput) -> CodeReading {
    let mut out = FactCollector::new(input, "rust");
    let files: BTreeSet<&str> = input.scope.files().iter().map(String::as_str).collect();
    let mut crates = Crates::new(input.sources);
    let mut sources = vec![];
    // `#[cfg(test)] mod x;` で読み込むファイルは、テストのファイル
    let mut test_files = BTreeSet::new();
    for path in out.paths_with(&[".rs"]) {
        let Some((file, text)) = out.read_text(path) else { continue };
        let tokens = lex(&text);
        let source = RustSource { file, code: without_comments(&tokens), items: read_items(&tokens), place: crates.place_of(path) };
        let declared = source.items.module_files.iter().filter(|m| m.is_test || source.items.is_test);
        test_files.extend(declared.filter_map(|m| source.place.file_of_declaration(&files, path, m)));
        sources.push(source);
    }
    for source in &sources {
        let path = &source.file.path;
        let is_test = source.items.is_test || is_test_path(path) || test_files.contains(path);
        match input.scope.place_of(path) {
            None if is_test => {}
            None => out.count_unmapped(path),
            Some(place) => {
                if !out.module(path, &place, &source.place.full_name(), &source.file) {
                    continue;
                }
                if !is_test {
                    types(&mut out, source, &place);
                    dependencies(&mut out, source, &files);
                }
            }
        }
        source.items.tests.iter().for_each(|t| test(&mut out, source, t));
    }
    out.finish("rust")
}

fn is_test_path(path: &str) -> bool {
    format!("/{path}").contains("/tests/") || base(path) == "tests.rs"
}

fn types(out: &mut FactCollector, source: &RustSource, place: &CodePlace) {
    for t in &source.items.types {
        let members = members::rust::read(&source.code, &t.name, t.line);
        out.type_declared(&source.file.path, place, &source.file, TypeDeclaration { name: &t.name, line: t.line, members });
    }
}

fn dependencies(out: &mut FactCollector, source: &RustSource, files: &BTreeSet<&str>) {
    let RustSource { file, items, place, .. } = source;
    for m in items.module_files.iter().filter(|m| !m.is_test) {
        if place.file_of_declaration(files, &file.path, m).is_none() {
            out.unobserved(format!("{}:{} の mod {}", file.path, m.line, m.name), "読み込む先のファイルが検査範囲に無い");
        }
    }
    let mut has_unknown_crate = false;
    for path in items.paths.iter().filter(|p| !p.is_test) {
        match place.resolve(files, items, &path.module, &path.segments) {
            Resolved::File(target) => out.depends_on(&file.path, &target, file, path.line, vec![("via", JsonValue::str(path.via))]),
            Resolved::External => {}
            Resolved::UnknownCrate => has_unknown_crate = true,
        }
    }
    let is_external = |module: &[String], path: &[String]| matches!(place.resolve(files, items, module, path), Resolved::External);
    out.runs_processes(&file.path, file, processes::rust(&items.paths, is_external));
    if has_unknown_crate {
        out.unobserved(format!("{} の crate:: のパス", file.path), "Cargo.toml が無く、クレートの根を特定できない");
    }
}

/// テストの名前は、cargo test が出す名前（モジュールのパスと関数の名前）にする。
fn test(out: &mut FactCollector, source: &RustSource, t: &TestFunction) {
    let ids = TestedIds::in_texts(&t.texts).with_name(&t.name);
    let name = [&source.place.module[..], &t.module, std::slice::from_ref(&t.name)].concat().join("::");
    out.tested(&ids, &name, &source.file, t.line);
}

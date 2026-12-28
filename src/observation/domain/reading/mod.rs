//! コード解析：言語ごとにソースを読み、観測事実と未観測にする。
//!
//! | ファイル | 内容 |
//! |---|---|
//! | [`collector`] | どの言語も使う、観測事実と未観測の組み立て |
//! | [`token`]・[`cursor`]・[`c_lexer`] | 語と、字句解析の共通の部分 |
//! | [`members`] | 型の項目（declares_field）の読み取り |
//! | [`processes`] | プロセスを起動する書き方（runs_process。Go のほか） |
//! | [`go`]・[`go_syntax`] | Go |
//! | [`java`] | Java |
//! | [`typescript`]・[`typescript_modules`]・[`typescript_tests`] | TypeScript と Vue |
//! | [`python`]・[`python_lexer`] | Python |
//! | [`rust`]・[`rust_lexer`]・[`rust_items`]・[`rust_crates`] | Rust |
//! | [`cobol`]・[`cobol_text`] | NetCOBOL |
//! | [`cedar`] | Cedar のスキーマ |

pub mod c_lexer;
pub mod cedar;
pub mod cobol;
pub mod cobol_text;
pub mod collector;
pub mod cursor;
pub mod go;
pub mod go_syntax;
pub mod java;
pub mod members;
pub mod processes;
pub mod python;
pub mod python_lexer;
pub mod rust;
pub mod rust_crates;
pub mod rust_items;
pub mod rust_lexer;
pub mod token;
pub mod typescript;
pub mod typescript_modules;
pub mod typescript_tests;

use super::code_scope::CodeScope;
use super::fact::Fact;
use super::source_files::SourceFiles;
use super::unobserved::Unobserved;
use crate::foundation::domain::path::{clean, dir};
use crate::specification::domain::field::Reader;

/// コード解析に渡すもの。
#[derive(Clone, Copy)]
pub struct ReadingInput<'a> {
    pub sources: &'a dyn SourceFiles,
    pub scope: &'a CodeScope,
    /// field.yaml の読み方（文字コードや、言語ごとの設定）
    pub reader: &'a Reader,
    pub tool_version: &'a str,
}

/// コード解析の結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CodeReading {
    pub facts: Vec<Fact>,
    pub unobserved: Vec<Unobserved>,
}

/// 1 つの言語のコード解析。
pub type LanguageReading = fn(&ReadingInput) -> CodeReading;

/// 言語のコード解析。このバージョンで読めない言語なら None。
pub fn reading_of(lang: &str) -> Option<LanguageReading> {
    Some(match lang {
        "go" => go::read,
        "java" => java::read,
        "typescript" => typescript::read,
        "python" => python::read,
        "netcobol" => cobol::read,
        "rust" => rust::read,
        "cedar" => cedar::read,
        _ => return None,
    })
}

/// 言語のコード解析が、テストも読むか。NetCOBOL のテストは Go で書くので、NetCOBOL の解析は読まない。
/// Cedar にはテストの書き方が無いが、0.9.19 と同じく、読むものとして数える。
pub fn reads_tests(lang: &str) -> bool {
    reading_of(lang).is_some() && lang != "netcobol"
}

/// ファイルのあるフォルダー。ルートの直下なら `.`。
fn folder_of(path: &str) -> String {
    clean(&dir(path))
}

/// 空の部分を除いてつなぎ、`..` などを整理する。
fn join_path(parts: &[&str]) -> String {
    let parts: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    if parts.is_empty() { String::new() } else { clean(&parts.join("/")) }
}

//! 検査範囲のコードと、コードの場所が属するコンテキスト・層。

use super::source_files::SourceFiles;
use crate::foundation::domain::path::match_path;
use crate::specification::domain::field::{CodeContext, FieldCode};

/// コードの場所が属するコンテキストと層。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodePlace {
    pub context: String,
    pub layer: String,
}

/// 検査範囲に入るファイルの一覧と、場所とコンテキストの対応。
#[derive(Debug, Clone, Default)]
pub struct CodeScope {
    files: Vec<String>,
    contexts: Vec<CodeContext>,
}

impl CodeScope {
    /// field.yaml の `code` から決める。`code` が無ければ、ファイルも対応も無い検査範囲になる。
    pub fn of(code: Option<&FieldCode>, sources: &dyn SourceFiles) -> CodeScope {
        let Some(code) = code else { return CodeScope::default() };
        let mut files = sources.candidates();
        files.retain(|path| is_in_scope(code, path));
        files.sort();
        CodeScope { files, contexts: code.contexts.clone() }
    }

    /// 検査範囲に入るファイル。パスの順。
    pub fn files(&self) -> &[String] {
        &self.files
    }

    /// ファイルが属するコンテキストと層。`code.contexts` の、最初に当てはまったもの。
    pub fn place_of(&self, path: &str) -> Option<CodePlace> {
        place_in(&self.contexts, path)
    }
}

/// パスが、検査範囲のコード（include に当てはまり、exclude に当てはまらない）か。
pub fn is_in_scope(code: &FieldCode, path: &str) -> bool {
    let any = |patterns: &[String]| patterns.iter().any(|pattern| match_path(pattern, path));
    any(&code.include) && !any(&code.exclude)
}

/// パスが属するコンテキストと層。対応の一覧の、最初に当てはまったもの。
pub fn place_in(contexts: &[CodeContext], path: &str) -> Option<CodePlace> {
    let found = contexts.iter().find(|c| match_path(&c.r#match, path))?;
    Some(CodePlace { context: found.context.clone(), layer: found.layer.clone() })
}

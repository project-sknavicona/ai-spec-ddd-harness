//! 言い換えの候補を調べるファイルの選び方。

use crate::foundation::domain::path::base;

/// 資料のファイルを探すパターン。
pub const DOCUMENT_PATTERNS: [&str; 6] =
    ["spec/stories/*.yaml", "spec/*.yaml", "spec/*/*.yaml", "spec/*/*/*.yaml", "spec/detail/*.md", "demo/*.yaml"];

/// コードの読み方。文字列とコメントの書き方で分ける。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeStyle {
    /// `//` と `/* */` のコメント
    Slash,
    /// `//` と `/* */` のコメントで、`'` は文字とライフタイム
    Rust,
    /// `#` のコメント
    Hash,
    /// タグ
    Markup,
}

impl CodeStyle {
    /// ファイルの読み方を拡張子で決める。コードでなければ None。
    pub fn of(path: &str) -> Option<CodeStyle> {
        let (_, extension) = path.rsplit_once('.')?;
        match extension {
            "rs" => Some(CodeStyle::Rust),
            "go" | "js" | "mjs" | "cjs" | "ts" | "jsx" | "tsx" | "java" | "kt" | "kts" | "cs" | "swift" | "c" | "h" | "cc" | "cpp" | "hpp"
            | "php" | "dart" | "scala" | "vue" | "svelte" => Some(CodeStyle::Slash),
            "py" | "rb" | "sh" | "bash" | "ps1" => Some(CodeStyle::Hash),
            "html" | "htm" => Some(CodeStyle::Markup),
            _ => None,
        }
    }
}

/// 引数でファイルを指定しないときに調べるコードか。テストのファイルは調べない。
pub fn is_searched_code(path: &str) -> bool {
    CodeStyle::of(path).is_some() && !is_test(path)
}

/// コードを探すときに入らないフォルダーか（どの深さでも）。依存・生成物・文書など。
pub fn is_skipped_folder(folder: &str) -> bool {
    const SKIPPED: [&str; 12] =
        ["node_modules", "vendor", "target", "dist", "build", "out", "bin", "obj", "demo", "docs", "testdata", "__pycache__"];
    let name = base(folder);
    name.starts_with('.') || SKIPPED.contains(&name)
}

fn is_test(path: &str) -> bool {
    let name = base(path);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let named = stem.starts_with("test_") || ["_test", ".test", ".spec", "Test", "Tests"].iter().any(|end| stem.ends_with(end));
    named || path.split('/').any(|part| matches!(part, "test" | "tests" | "testdata" | "__tests__" | "spec"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_and_skipped_folders() {
        for test in ["a/b_test.go", "src/x.spec.ts", "tests/t.py", "test_a.py", "ATests.java"] {
            assert!(!is_searched_code(test), "{test}");
        }
        assert!(is_searched_code("internal/a/b.go") && !is_searched_code("a/b.yaml") && !is_searched_code("Makefile"));
        assert!(is_skipped_folder("a/.cache") && is_skipped_folder("a/dist") && !is_skipped_folder("dist/a"));
    }
}

//! 言い換えの候補を調べる。ファイルは書き換えない。

use std::path::{Path, PathBuf};

use crate::foundation::infrastructure::files;
use crate::showcase::domain::visible_text::visible_text;
use crate::showcase::domain::wording_dictionary::{PROJECT_DICTIONARY, WordingDictionary};
use crate::showcase::domain::wording_target::{CodeStyle, DOCUMENT_PATTERNS, is_searched_code, is_skipped_folder};

/// 組み込みの辞書に、案件の辞書を重ねる。案件の辞書が無いか UTF-8 でなければ、組み込みの辞書だけを使う。
pub fn load_dictionary(root: &Path) -> Result<WordingDictionary, String> {
    let builtin = WordingDictionary::builtin();
    match std::fs::read_to_string(files::join(root, PROJECT_DICTIONARY)) {
        Ok(yaml) => builtin.with_project(&yaml),
        Err(_) => Ok(builtin),
    }
}

/// 引数でファイルを指定しないときに調べる資料。
pub fn documents(root: &Path) -> Vec<String> {
    let mut found: Vec<String> = DOCUMENT_PATTERNS.iter().flat_map(|pattern| files::glob(root, pattern)).collect();
    found.sort();
    found.dedup();
    found
}

/// 引数でファイルを指定しないときに調べるコード。
pub fn code_files(root: &Path) -> Vec<String> {
    files::walk(root, &is_skipped_folder).into_iter().filter(|path| is_searched_code(path)).collect()
}

/// 1 つのファイルの候補を、出力する行の形で返す。path は、ルートからの相対パスか絶対パス。読めなければ理由を返す。
pub fn suggestions_in(root: &Path, path: &str, dictionary: &WordingDictionary) -> Result<Vec<String>, String> {
    let file = if Path::new(path).is_absolute() { PathBuf::from(path) } else { files::join(root, path) };
    let content = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    let text = match CodeStyle::of(path) {
        Some(style) => visible_text(style, &content),
        None => content,
    };
    Ok(suggestion_lines(dictionary, path, &text))
}

/// 文の候補を、出力する行の形で返す。
pub fn suggestion_lines(dictionary: &WordingDictionary, path: &str, text: &str) -> Vec<String> {
    dictionary.suggestions(text).iter().map(|suggestion| suggestion.to_line(path)).collect()
}

//! TypeScript の import の指定を、検査範囲のファイルに直す。tsconfig.json の baseUrl と paths（パスの別名）も使う。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;

use super::c_lexer::{Syntax, lex};
use super::token::TokenKind;
use super::{folder_of, join_path};
use crate::foundation::domain::json::{JsonValue, compact_escaped};
use crate::foundation::domain::json_read;
use crate::foundation::domain::path::clean;

/// TypeScript のファイルの拡張子。
pub const EXTENSIONS: [&str; 4] = [".ts", ".tsx", ".mts", ".cts"];

/// tsconfig.json の、読み込みの解決に使う設定。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsConfig {
    /// tsconfig.json のあるフォルダー
    folder: String,
    base_url: String,
    /// パスの別名 → 行き先の候補。名前の順に調べる
    paths: BTreeMap<String, Vec<String>>,
}

static TRAILING_COMMA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r",(\s*[}\]])").expect("正規表現は正しい"));

impl TsConfig {
    /// 設定を読む。コメントと末尾のカンマは取り除く。形が違えば None。
    pub fn parse(path: &str, text: &str) -> Option<TsConfig> {
        let mut json = String::new();
        for t in lex(text, Syntax::Json) {
            match t.kind {
                TokenKind::Comment => {}
                TokenKind::String => json.push_str(&compact_escaped(&JsonValue::str(&t.text))),
                _ => json.push_str(&t.text),
            }
            json.push(' ');
        }
        let value = json_read::parse(&TRAILING_COMMA.replace_all(&json, "$1")).ok()?;
        let options = object_item(object(&value)?, "compilerOptions")?;
        let base_url = match item(options, "baseUrl") {
            None => String::new(),
            Some(value) => value.as_str()?.to_string(),
        };
        let mut paths = BTreeMap::new();
        for (alias, targets) in object_item(options, "paths")? {
            paths.insert(alias.clone(), targets_of(targets)?);
        }
        Some(TsConfig { folder: folder_of(path), base_url, paths })
    }
}

type Items = [(String, JsonValue)];

/// オブジェクトの中身。null は空とみなす。ほかの形なら None。
fn object(value: &JsonValue) -> Option<&Items> {
    match value {
        JsonValue::Object(items) => Some(items),
        JsonValue::Null => Some(&[]),
        _ => None,
    }
}

/// 項目。同じ綴りを優先し、無ければ大文字と小文字を区別せずに探す。2 回書いてあれば後のもの。null は無いとみなす。
fn item<'a>(items: &'a Items, key: &str) -> Option<&'a JsonValue> {
    let exact = items.iter().rev().find(|(k, _)| k == key);
    let found = exact.or_else(|| items.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(key)));
    found.map(|(_, value)| value).filter(|value| **value != JsonValue::Null)
}

/// オブジェクトの項目。無ければ空。ほかの形なら None。
fn object_item<'a>(items: &'a Items, key: &str) -> Option<&'a Items> {
    item(items, key).map_or(Some(&[]), object)
}

fn targets_of(value: &JsonValue) -> Option<Vec<String>> {
    match value {
        JsonValue::Null => Some(vec![]),
        JsonValue::Array(targets) => {
            targets.iter().map(|t| if *t == JsonValue::Null { Some(String::new()) } else { t.as_str().map(str::to_string) }).collect()
        }
        _ => None,
    }
}

/// import の指定の行き先。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    File(String),
    /// 外のパッケージ。依存にしない
    External,
    /// 決められない。理由を持つ
    Unknown(String),
}

/// import の指定を、ファイルに直す手段。
pub struct ModuleResolver<'a> {
    pub files: BTreeSet<&'a str>,
    pub config: Option<TsConfig>,
}

impl ModuleResolver<'_> {
    /// from のファイルに書いた指定 specifier の行き先。
    pub fn resolve(&self, from: &str, specifier: &str) -> Resolved {
        if matches!(specifier, "." | "..") || specifier.starts_with("./") || specifier.starts_with("../") {
            let found = self.file(&join_path(&[&folder_of(from), specifier]));
            return found.map_or_else(|| Resolved::Unknown("読み込む先のファイルが検査範囲に無い".to_string()), Resolved::File);
        }
        let Some(config) = &self.config else { return Resolved::External };
        let from_base = |target: &str| self.file(&join_path(&[&config.folder, &config.base_url, target]));
        let aliased = config.paths.iter().find_map(|(alias, targets)| Some((alias, targets, alias_rest(alias, specifier)?)));
        if let Some((alias, targets, rest)) = aliased {
            let found = targets.iter().find_map(|target| from_base(&target.replacen('*', rest, 1)));
            return found.map_or_else(|| Resolved::Unknown(format!("tsconfig.json のパスの別名 {alias} で解決できない")), Resolved::File);
        }
        if config.base_url.is_empty() {
            return Resolved::External;
        }
        from_base(specifier).map_or(Resolved::External, Resolved::File)
    }

    /// 拡張子や index を補って、検査範囲のファイルを探す。`.js` と書いて `.ts` を指す書き方も読む。
    fn file(&self, path: &str) -> Option<String> {
        let path = clean(path);
        let mut candidates = vec![path.clone()];
        candidates.extend(EXTENSIONS.iter().map(|x| format!("{path}{x}")));
        candidates.push(format!("{path}.d.ts"));
        candidates.extend(EXTENSIONS.iter().map(|x| format!("{path}/index{x}")));
        if let Some(stem) = path.strip_suffix(".js") {
            candidates.extend([format!("{stem}.ts"), format!("{stem}.tsx")]);
        }
        candidates.into_iter().find(|c| self.files.contains(c.as_str()))
    }
}

/// 別名に当てはまれば、`*` に当たる部分。`*` の無い別名なら空。
fn alias_rest<'a>(alias: &str, specifier: &'a str) -> Option<&'a str> {
    match alias.split_once('*') {
        Some((before, after)) => specifier.strip_prefix(before)?.strip_suffix(after),
        None => (alias == specifier).then_some(""),
    }
}

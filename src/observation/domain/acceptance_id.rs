//! テストに書かれた ID の番号の部分：受入基準（値オブジェクト AcceptanceId）と環境契約（EnvironmentId）。

use std::collections::BTreeSet;
use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

use crate::specification::domain::identifier::{NUMBER_PATTERN, is_number, is_time_number, number_part, split_child, split_top};

/// 受入基準の ID の番号の部分（`AC-<機能の番号>-<番号>`）。テストはこの形で受入基準を指す（POL-0303-AC-READ）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AcceptanceId(String);

/// 文章の中の書き方。後ろのキーワードも読む。前後が英数字か `_` なら ID ではない。
/// 境目は ASCII だけで調べるので、日本語の文字が続いていても読める。
static IN_TEXT: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"(?-u:\b)AC-{NUMBER_PATTERN}-[0-9]{{2,}}(?:-[A-Z][A-Z0-9]*)*(?-u:\b)")));
/// 関数の名前の中の書き方。名前に `-` は使えないので、`_` で区切る。
static IN_NAME: LazyLock<Regex> = LazyLock::new(|| pattern(&format!("AC_?({NUMBER_PATTERN})_([0-9]{{2,}})")));
/// 大文字と小文字を区別しない。ASCII だけを同じとみなす。
static IN_NAME_ANY_CASE: LazyLock<Regex> = LazyLock::new(|| pattern(&format!("(?i-u)AC_?({NUMBER_PATTERN})_([0-9]{{2,}})")));

/// 環境契約の ID の番号の部分（`ENV-<番号>`）。テストは、受入基準と同じ場所と書き方で環境契約を指す（POL-0304-ENV-READ）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EnvironmentId(String);

static ENV_IN_TEXT: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"(?-u:\b)ENV-{NUMBER_PATTERN}(?:-[A-Z][A-Z0-9]*)*(?-u:\b)")));
/// 関数の名前の中の、番号の前まで。
static ENV_IN_NAME: LazyLock<Regex> = LazyLock::new(|| pattern("ENV_?"));
static ENV_IN_NAME_ANY_CASE: LazyLock<Regex> = LazyLock::new(|| pattern("(?i-u)ENV_?"));

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("ID の正規表現は正しい")
}

impl EnvironmentId {
    /// 関数の名前に書かれた ID。大文字の `ENV` だけを読む（Go）。
    fn in_upper_case_name(name: &str) -> impl Iterator<Item = EnvironmentId> {
        ENV_IN_NAME.find_iter(name).filter_map(|m| EnvironmentId::at_start(&name[m.end()..], false))
    }

    /// 関数の名前に書かれた ID。小文字の `env` も読む（Java・Python・Rust）。
    fn in_name(name: &str) -> impl Iterator<Item = EnvironmentId> {
        ENV_IN_NAME_ANY_CASE.find_iter(name).filter_map(|m| EnvironmentId::at_start(&name[m.end()..], true))
    }

    /// 名前の `ENV_` の後ろから、番号を読む。`ENV_0001Read` のように、番号の後ろに区切りの無い名前がある。
    /// 続く英数字の全体が 8 文字の番号のときだけ、8 文字の番号と読む。それ以外は、先頭の 4 桁以上の数字を番号とする。
    fn at_start(rest: &str, reads_lower_case: bool) -> Option<EnvironmentId> {
        let word = &rest[..rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len())];
        let upper = word.to_ascii_uppercase();
        let is_one_case = word == upper || (reads_lower_case && word == word.to_ascii_lowercase());
        if is_one_case && is_time_number(&upper) {
            return Some(EnvironmentId(format!("ENV-{upper}")));
        }
        let digits = &word[..word.find(|c: char| !c.is_ascii_digit()).unwrap_or(word.len())];
        is_number(digits).then(|| EnvironmentId(format!("ENV-{digits}")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 1 つのテストが指す ID。番号の順に並べ、重なりは除く。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TestedIds {
    pub acceptance: BTreeSet<AcceptanceId>,
    pub environment: BTreeSet<EnvironmentId>,
}

impl TestedIds {
    /// 文章（コメントや文字列）に書かれた ID。
    pub fn in_texts<S: AsRef<str>>(texts: &[S]) -> TestedIds {
        let environment = texts.iter().flat_map(|text| ENV_IN_TEXT.find_iter(text.as_ref())).filter(|m| split_top(m.as_str()).is_some());
        TestedIds { environment: environment.map(|m| EnvironmentId(number_part(m.as_str()).to_string())).collect(), acceptance: ids_in_texts(texts) }
    }

    /// 関数の名前に書かれた ID も加える。大文字の `AC`・`ENV` だけを読む（Go）。
    pub fn with_upper_case_name(self, name: &str) -> TestedIds {
        self.with(AcceptanceId::in_upper_case_name(name), EnvironmentId::in_upper_case_name(name))
    }

    /// 関数の名前に書かれた ID も加える。小文字も読む（Java・Python・Rust）。
    pub fn with_name(self, name: &str) -> TestedIds {
        self.with(AcceptanceId::in_name(name), EnvironmentId::in_name(name))
    }

    fn with(mut self, acceptance: impl Iterator<Item = AcceptanceId>, environment: impl Iterator<Item = EnvironmentId>) -> TestedIds {
        self.acceptance.extend(acceptance);
        self.environment.extend(environment);
        self
    }

    /// 外側のまとまり（TypeScript の describe）が指す ID も加える。
    pub fn include(&mut self, outer: &TestedIds) {
        self.acceptance.extend(outer.acceptance.iter().cloned());
        self.environment.extend(outer.environment.iter().cloned());
    }
}

impl AcceptanceId {
    /// 文章（コメントや文字列）に書かれた ID。
    pub fn in_text(text: &str) -> impl Iterator<Item = AcceptanceId> {
        IN_TEXT.find_iter(text).filter(|m| split_child(m.as_str()).is_some()).map(|m| AcceptanceId(number_part(m.as_str()).to_string()))
    }

    /// 関数の名前に書かれた ID。大文字の `AC` だけを読む（Go）。
    pub fn in_upper_case_name(name: &str) -> impl Iterator<Item = AcceptanceId> {
        AcceptanceId::in_name_like(&IN_NAME, name)
    }

    /// 関数の名前に書かれた ID。小文字の `ac` も読む（Java・Python・Rust）。
    pub fn in_name(name: &str) -> impl Iterator<Item = AcceptanceId> {
        AcceptanceId::in_name_like(&IN_NAME_ANY_CASE, name)
    }

    fn in_name_like(pattern: &'static Regex, name: &str) -> impl Iterator<Item = AcceptanceId> {
        let numbers = pattern.captures_iter(name).map(|c| (c[1].to_ascii_uppercase(), c[2].to_string()));
        numbers.filter(|(feature, _)| is_number(feature)).map(|(feature, number)| AcceptanceId(format!("AC-{feature}-{number}")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AcceptanceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 文章のどれかに書かれた ID。重なりを除き、番号の順に並べる。
pub fn ids_in_texts<S: AsRef<str>>(texts: &[S]) -> BTreeSet<AcceptanceId> {
    texts.iter().flat_map(|text| AcceptanceId::in_text(text.as_ref())).collect()
}

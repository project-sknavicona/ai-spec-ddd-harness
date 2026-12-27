//! テストに書かれた ID の番号の部分：受入基準（値オブジェクト AcceptanceId）と環境契約（EnvironmentId）。

use std::collections::BTreeSet;
use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

use crate::specification::domain::identifier::number_part;

/// 受入基準の ID の番号の部分（`AC-<機能の番号>-<番号>`）。テストはこの形で受入基準を指す（POL-0303-AC-READ）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AcceptanceId(String);

/// 文章の中の書き方。後ろのキーワードも読む。前後が英数字か `_` なら ID ではない。
/// 境目は ASCII だけで調べるので、日本語の文字が続いていても読める。
static IN_TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)AC-[0-9]{4,}-[0-9]{2,}(?:-[A-Z][A-Z0-9]*)*(?-u:\b)").expect("ID の正規表現は正しい"));
/// 関数の名前の中の書き方。名前に `-` は使えないので、`_` で区切る。
static IN_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"AC_?([0-9]{4,})_([0-9]{2,})").expect("ID の正規表現は正しい"));
static IN_NAME_ANY_CASE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)AC_?([0-9]{4,})_([0-9]{2,})").expect("ID の正規表現は正しい"));

/// 環境契約の ID の番号の部分（`ENV-<番号>`）。テストは、受入基準と同じ場所と書き方で環境契約を指す（POL-0304-ENV-READ）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EnvironmentId(String);

static ENV_IN_TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)ENV-[0-9]{4,}(?:-[A-Z][A-Z0-9]*)*(?-u:\b)").expect("ID の正規表現は正しい"));
static ENV_IN_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"ENV_?([0-9]{4,})").expect("ID の正規表現は正しい"));
static ENV_IN_NAME_ANY_CASE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)ENV_?([0-9]{4,})").expect("ID の正規表現は正しい"));

impl EnvironmentId {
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
        let environment = texts.iter().flat_map(|text| ENV_IN_TEXT.find_iter(text.as_ref()));
        TestedIds { environment: environment.map(|m| EnvironmentId(number_part(m.as_str()).to_string())).collect(), acceptance: ids_in_texts(texts) }
    }

    /// 関数の名前に書かれた ID も加える。大文字の `AC`・`ENV` だけを読む（Go）。
    pub fn with_upper_case_name(self, name: &str) -> TestedIds {
        self.with(AcceptanceId::in_upper_case_name(name), &ENV_IN_NAME, name)
    }

    /// 関数の名前に書かれた ID も加える。小文字も読む（Java・Python・Rust）。
    pub fn with_name(self, name: &str) -> TestedIds {
        self.with(AcceptanceId::in_name(name), &ENV_IN_NAME_ANY_CASE, name)
    }

    fn with(mut self, acceptance: impl Iterator<Item = AcceptanceId>, environment: &Regex, name: &str) -> TestedIds {
        self.acceptance.extend(acceptance);
        self.environment.extend(environment.captures_iter(name).map(|c| EnvironmentId(format!("ENV-{}", &c[1]))));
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
        IN_TEXT.find_iter(text).map(|m| AcceptanceId(number_part(m.as_str()).to_string()))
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
        pattern.captures_iter(name).map(|c| AcceptanceId(format!("AC-{}-{}", &c[1], &c[2])))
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

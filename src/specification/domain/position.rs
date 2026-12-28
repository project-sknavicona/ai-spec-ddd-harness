//! 仕様の要素の位置と、形の誤り。

use std::collections::BTreeMap;
use std::fmt;

/// 形の誤りを表す法則の ID。
pub const LAW_SCHEMA: &str = "SPEC-SCHEMA";
/// ID と参照の誤りを表す法則の ID。
pub const LAW_ID: &str = "SPEC-ID";
/// 理由の抜けを表す法則の ID。
pub const LAW_RATIONALE: &str = "SPEC-RATIONALE";

/// 仕様の要素の位置。line が 0 なら、行は分からない（ファイルだけを指す）。
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    /// 案件のルートからの相対パス（`/` 区切り）
    pub file: String,
    pub line: usize,
}

impl Position {
    pub fn new(file: &str, line: usize) -> Position {
        Position { file: file.to_string(), line }
    }

    /// 行の分からない位置。
    pub fn file_only(file: &str) -> Position {
        Position::new(file, 0)
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            0 => f.write_str(&self.file),
            line => write!(f, "{}:{line}", self.file),
        }
    }
}

/// 仕様の形の誤り 1 件。指摘の型に入れるのは判定（verdict）の役目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// [`LAW_SCHEMA`]・[`LAW_ID`]・[`LAW_RATIONALE`] のどれか
    pub law: &'static str,
    pub at: Position,
    pub message: String,
    /// どのモデルにも無い値オブジェクトを指しているか。これから作る名前かもしれないので、判定が保留することがある
    pub is_missing_value_object: bool,
}

/// 名前で呼ぶ要素のうち、`touches` などから名前だけで指せる種類。調べる順に並べる。
const NAMED_KINDS: [&str; 5] = ["aggregate", "value_object", "event", "command", "context"];
/// 公開契約の種類（使っている外部のもの・公開しているもの）。調べる順に並べる。
const CONTRACT_KINDS: [&str; 2] = ["externalcontract", "publiccontract"];

/// ID と名前を持つ要素の位置の表。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Positions {
    ids: BTreeMap<String, Vec<Position>>,
    /// 種類と名前 → 最初に見つかった位置
    names: BTreeMap<(String, String), Position>,
    /// 種類と名前とファイル → そのファイルの中で最後に書いた位置
    names_in_file: BTreeMap<(String, String, String), Position>,
}

impl Positions {
    pub fn add_id(&mut self, id: &str, at: Position) {
        self.ids.entry(id.to_string()).or_default().push(at);
    }

    pub fn add_name(&mut self, kind: &str, name: &str, at: Position) {
        let key = (kind.to_string(), name.to_string());
        self.names_in_file.insert((key.0.clone(), key.1.clone(), at.file.clone()), at.clone());
        self.names.entry(key).or_insert(at);
    }

    /// ID のある位置。ID が重複していれば、最初に読んだ所。
    pub fn of_id(&self, id: &str) -> Option<&Position> {
        self.ids.get(id)?.first()
    }

    /// ID と、それを書いたすべての位置。ID の順。
    pub fn ids(&self) -> impl Iterator<Item = (&str, &[Position])> {
        self.ids.iter().map(|(id, at)| (id.as_str(), at.as_slice()))
    }

    /// 種類（`context`・`aggregate` など）と名前で決まる要素の、最初に見つかった位置。
    pub fn of_name(&self, kind: &str, name: &str) -> Option<&Position> {
        self.names.get(&(kind.to_string(), name.to_string()))
    }

    /// 同じ名前がほかのファイルにもあり得る要素の、そのファイルの中での位置。
    pub fn of_name_in(&self, kind: &str, name: &str, file: &str) -> Option<&Position> {
        self.names_in_file.get(&(kind.to_string(), name.to_string(), file.to_string()))
    }

    /// 名前と位置のすべて。同じ名前がほかのファイルにもあれば、それぞれの位置を返す。
    pub fn names(&self) -> impl Iterator<Item = (&str, &Position)> {
        self.names.iter().map(|((_, name), at)| (name.as_str(), at)).chain(self.names_in_file.iter().map(|((_, name, _), at)| (name.as_str(), at)))
    }

    /// 要素（ID か、集約・値オブジェクト・イベント・操作・コンテキストの名前）の位置。公開契約は探さない。
    pub fn of_element(&self, element: &str) -> Option<&Position> {
        self.of_id(element).or_else(|| NAMED_KINDS.iter().find_map(|kind| self.of_name(kind, element)))
    }

    /// 公開契約（使っている外部のもの・公開しているもの）の位置。
    pub fn of_contract(&self, name: &str) -> Option<&Position> {
        CONTRACT_KINDS.iter().find_map(|kind| self.of_name(kind, name))
    }
}

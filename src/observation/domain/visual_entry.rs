//! 集約 VisualEntry：AI の目視 1 件（`.sdh/visual/*.ndjson` の 1 行）と、その検査。
//! 状態は保存せず、読むたびに求める（INV-0304-CHECKED）。

use std::collections::BTreeMap;

use super::code_scope::{CodePlace, CodeScope};
use super::fact::{Evidence, Fact, FactKind, Origin, SourceLocation};
use super::source_digest::SourceDigest;
use super::source_files::SourceFiles;
use crate::foundation::domain::json::JsonValue;
use crate::foundation::domain::json_read;
use crate::foundation::domain::path::is_absolute;
use crate::foundation::domain::text::quote;

/// 目視の状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualStatus {
    /// 有効。観測事実として使う
    Fresh,
    /// 出典のファイルが、目視の後に変わった
    Stale,
    /// 形か出典が誤っている
    Invalid,
}

impl VisualStatus {
    /// `sdh visual verify --format json` に出す名前。
    pub fn name(self) -> &'static str {
        match self {
            VisualStatus::Fresh => "ok",
            VisualStatus::Stale => "stale",
            VisualStatus::Invalid => "invalid",
        }
    }
}

/// 失効：目視した後に出典のファイルが変わり、目視を根拠に使えなくなったこと。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stale {
    /// 出典のファイルの、今のハッシュ値。目視をやり直すときに書く値になる
    pub current: SourceDigest,
}

impl Stale {
    /// 目視に書いてあるハッシュ値 seen が、今の値 current と違えば、失効とする。
    pub fn detect(seen: &SourceDigest, current: &SourceDigest) -> Option<Stale> {
        (seen != current).then(|| Stale { current: current.clone() })
    }

    pub fn reason(&self) -> &'static str {
        "出典のファイルが、目視の後に変わった"
    }
}

/// 検査の結果。状態ごとに、持つものが違う。
#[derive(Debug, Clone, PartialEq)]
enum Checked {
    Fresh(Fact),
    Stale(Stale),
    /// 誤っている理由
    Invalid(String),
}

/// 目視 1 件。
#[derive(Debug, Clone, PartialEq)]
pub struct VisualEntry {
    file: String,
    line: usize,
    source: String,
    checked: Checked,
}

impl VisualEntry {
    /// 目視のファイル。
    pub fn file(&self) -> &str {
        &self.file
    }

    /// 目視のファイルの行。ファイルごと読めないときは 0。
    pub fn line(&self) -> usize {
        self.line
    }

    /// 出典のファイル。読み取れないうちに誤りになったものは空。
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn status(&self) -> VisualStatus {
        match self.checked {
            Checked::Fresh(_) => VisualStatus::Fresh,
            Checked::Stale(_) => VisualStatus::Stale,
            Checked::Invalid(_) => VisualStatus::Invalid,
        }
    }

    /// 失効していれば、その内容。
    pub fn stale(&self) -> Option<&Stale> {
        if let Checked::Stale(stale) = &self.checked { Some(stale) } else { None }
    }

    /// 古いか誤っている理由。有効なら空。
    pub fn reason(&self) -> &str {
        match &self.checked {
            Checked::Fresh(_) => "",
            Checked::Stale(stale) => stale.reason(),
            Checked::Invalid(reason) => reason,
        }
    }

    /// 有効な目視の観測事実。出典の場所のコンテキストと層を、検査範囲の対応から足す。
    /// 場所は field.yaml から決まるので、AI には書かせず、書いてあっても置き換える。
    pub fn fact_in(&self, scope: &CodeScope) -> Option<Fact> {
        let Checked::Fresh(fact) = &self.checked else { return None };
        let JsonValue::Object(written) = fact.value() else { return Some(fact.clone()) };
        let mut items: BTreeMap<String, JsonValue> = written.iter().cloned().collect();
        let is_relation = fact.kind() == FactKind::Relation;
        let mut add = |place: Option<CodePlace>, prefix: &str| {
            if let Some(place) = place {
                items.insert(format!("{prefix}context"), JsonValue::str(&place.context));
                items.insert(format!("{prefix}layer"), JsonValue::str(&place.layer));
            }
        };
        add(scope.place_of(&self.source), if is_relation { "from_" } else { "" });
        let target = fact.value().get("target").and_then(JsonValue::as_str).filter(|_| is_relation);
        add(target.and_then(|t| scope.place_of(t)), "to_");
        Some(fact.with_value(JsonValue::object(items)))
    }
}

/// すべての目視を読んで検査する。ファイルのパスと行の順。
pub fn read_entries(sources: &dyn SourceFiles) -> Vec<VisualEntry> {
    let mut check = EntryCheck { sources, known: BTreeMap::new() };
    sources.visual_files().iter().flat_map(|file| check.file(file)).collect()
}

/// 1 つの目視のファイルを読んで検査する。
pub fn read_entries_of(sources: &dyn SourceFiles, file: &str) -> Vec<VisualEntry> {
    EntryCheck { sources, known: BTreeMap::new() }.file(file)
}

/// 誤りの理由と、そこまでに読み取れた出典のファイル。
struct Fault {
    source: String,
    reason: String,
}

impl From<&str> for Fault {
    fn from(reason: &str) -> Fault {
        Fault { source: String::new(), reason: reason.to_string() }
    }
}

const NOT_JSON: &str = "JSON として読めない";
const BAD_CONTENT: &str = "content が無いか、形が違う";

struct EntryCheck<'a> {
    sources: &'a dyn SourceFiles,
    /// 出典のファイル → 今のハッシュ値と行の数。無ければ None
    known: BTreeMap<String, Option<(SourceDigest, i64)>>,
}

impl EntryCheck<'_> {
    fn file(&mut self, file: &str) -> Vec<VisualEntry> {
        let Some(bytes) = self.sources.read(file) else {
            return vec![invalid(file, 0, "読めない".into())];
        };
        let text = String::from_utf8_lossy(&bytes);
        let lines = text.split('\n').enumerate().map(|(i, line)| (i + 1, line.trim())).filter(|(_, line)| !line.is_empty());
        lines.map(|(n, line)| self.entry(file, n, line).unwrap_or_else(|fault| invalid(file, n, fault))).collect()
    }

    fn entry(&mut self, file: &str, line: usize, text: &str) -> Result<VisualEntry, Fault> {
        let written = WrittenFact::parse(text)?;
        let location = SourceLocation::written(&written.source);
        let (source, source_line) = location.split();
        let source = source.to_string();
        let fault = |reason: String| Fault { source: source.clone(), reason };
        if is_absolute(&source) || source.split(['/', '\\']).any(|part| part == "..") {
            return Err(fault("出典のパスは、根からの相対パスでなければならない".into()));
        }
        let Some((digest, lines)) = self.source(&source) else {
            return Err(fault(format!("出典のファイル {source} が無い")));
        };
        if source_line < 0 || source_line > lines {
            return Err(fault(format!("出典の行 {source_line} が、{source} に無い")));
        }
        let checked = match Stale::detect(&written.digest, &digest) {
            Some(stale) => Checked::Stale(stale),
            None => {
                let evidence = Evidence { origin: Origin::Visual, source: location, digest: Some(digest), observer: format!("{file}#{line}") };
                Checked::Fresh(Fact::new(written.kind, &written.axis, &written.subject, &written.predicate, written.value, evidence))
            }
        };
        Ok(VisualEntry { file: file.to_string(), line, source, checked })
    }

    fn source(&mut self, path: &str) -> Option<(SourceDigest, i64)> {
        let sources = self.sources;
        let read = || {
            let bytes = sources.read(path)?;
            let line_breaks = bytes.iter().filter(|&&b| b == b'\n').count();
            Some((SourceDigest::of(&bytes), i64::try_from(line_breaks).unwrap_or(i64::MAX - 1) + 1))
        };
        self.known.entry(path.to_string()).or_insert_with(read).clone()
    }
}

fn invalid(file: &str, line: usize, Fault { source, reason }: Fault) -> VisualEntry {
    VisualEntry { file: file.to_string(), line, source, checked: Checked::Invalid(reason) }
}

/// 目視の行に書いてあるもの。
struct WrittenFact {
    kind: FactKind,
    axis: String,
    subject: String,
    predicate: String,
    value: JsonValue,
    source: String,
    digest: SourceDigest,
}

impl WrittenFact {
    fn parse(line: &str) -> Result<WrittenFact, Fault> {
        let line = first_value(line).ok_or(NOT_JSON)?;
        let line = Item::object(&line).ok_or(NOT_JSON)?;
        let [kind, axis, subject, predicate] = line.texts(["kind", "axis", "subject", "predicate"]).ok_or(NOT_JSON)?;
        let content = line.get("content").and_then(Item::object).ok_or(BAD_CONTENT)?;
        let evidence = content.get("evidence").unwrap_or(&JsonValue::Null);
        let evidence = Item::object(evidence).ok_or(BAD_CONTENT)?;
        let [origin, source, digest] = evidence.texts(["origin", "source", "digest"]).ok_or(BAD_CONTENT)?;
        if [&kind, &axis, &subject, &predicate].into_iter().any(String::is_empty) {
            return Err("kind・axis・subject・predicate のどれかが無い".into());
        }
        let Some(kind) = FactKind::from_name(&kind) else {
            return Err(format!("kind {} は観測事実の種類にない", quote(&kind)).as_str().into());
        };
        if origin != Origin::Visual.name() {
            return Err("evidence.origin は visual でなければならない".into());
        }
        if source.is_empty() || digest.is_empty() {
            return Err("evidence の source か digest が無い".into());
        }
        let value = content.get("value").cloned().map_or(JsonValue::Null, canonical);
        Ok(WrittenFact { kind, axis, subject, predicate, value, source, digest: SourceDigest::written(&digest) })
    }
}

/// オブジェクトの項目。名前の大文字と小文字を区別せず、2 回書いてあれば後のものを使う。
struct Item<'a>(&'a [(String, JsonValue)]);

impl<'a> Item<'a> {
    /// null は、項目の無いオブジェクトとみなす。
    fn object(value: &'a JsonValue) -> Option<Item<'a>> {
        match value {
            JsonValue::Object(items) => Some(Item(items)),
            JsonValue::Null => Some(Item(&[])),
            _ => None,
        }
    }

    fn get(&self, name: &str) -> Option<&'a JsonValue> {
        self.0.iter().rev().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value)
    }

    /// 文字列の項目。無いか null なら空。どれかがほかの形なら None。
    fn texts<const N: usize>(&self, names: [&str; N]) -> Option<[String; N]> {
        let text = |name: &str| match self.get(name) {
            None | Some(JsonValue::Null) => Some(String::new()),
            Some(value) => value.as_str().map(str::to_string),
        };
        let texts: Option<Vec<String>> = names.into_iter().map(text).collect();
        texts?.try_into().ok()
    }
}

/// 行の最初の JSON の値。後ろの余りは調べない。
fn first_value(line: &str) -> Option<JsonValue> {
    if let Ok(value) = json_read::parse(line) {
        return Some(value);
    }
    if !line.starts_with(['{', '[']) {
        return None;
    }
    let (mut depth, mut in_string, mut escaped) = (0i64, false, false);
    for (i, b) in line.bytes().enumerate() {
        match b {
            _ if escaped => escaped = false,
            b'\\' if in_string => escaped = true,
            b'"' => in_string = !in_string,
            _ if in_string => {}
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return json_read::parse(&line[..=i]).ok();
                }
            }
            _ => {}
        }
    }
    None
}

/// ID が書き方で変わらないように、大きすぎる整数（2^53 より大きい）を浮動小数点数にする。
fn canonical(value: JsonValue) -> JsonValue {
    const MAX_EXACT: u64 = 1 << 53;
    match value {
        JsonValue::Int(i) if i.unsigned_abs() > MAX_EXACT => JsonValue::Float(i as f64),
        JsonValue::Array(items) => JsonValue::Array(items.into_iter().map(canonical).collect()),
        JsonValue::Object(items) => JsonValue::object(items.into_iter().map(|(key, value)| (key, canonical(value)))),
        other => other,
    }
}

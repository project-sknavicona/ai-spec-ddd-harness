//! コード解析（sdh コマンドに組み込んだ、コードを機械で読む仕組み）の共通部分（03 の「コード解析が読む言語」）。

pub mod cedar;
pub mod clex;
pub mod encoding;
pub mod fields;
pub mod golang;
pub mod java;
pub mod netcobol;
pub mod python;
pub mod rust;
#[cfg(test)]
pub mod testutil;
pub mod typescript;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::fact::{self, Evidence, Fact};
use crate::gojson::Value;
use crate::spec::{CodeContext, FieldCode};
use crate::util::{dir, join, match_glob, sha256_hex, walk_files};
use crate::vmap;

/// / 区切りのパスがパターンに当てはまるかを見る。
/// パターンの ** は 0 個以上のフォルダーに、それ以外は path.Match の決まり（* ・? ・[…]）に当てはまる。
pub fn match_path(pattern: &str, p: &str) -> bool {
    let ps: Vec<&str> = pattern.split('/').collect();
    let ss: Vec<&str> = p.split('/').collect();
    match_segs(&ps, &ss)
}

fn match_segs(ps: &[&str], ss: &[&str]) -> bool {
    let (mut ps, mut ss) = (ps, ss);
    while !ps.is_empty() {
        if ps[0] == "**" {
            if ps.len() == 1 {
                return true;
            }
            return (0..=ss.len()).any(|i| match_segs(&ps[1..], &ss[i..]));
        }
        if ss.is_empty() || !match_glob(ps[0], ss[0]) {
            return false;
        }
        ps = &ps[1..];
        ss = &ss[1..];
    }
    ss.is_empty()
}

/// コードの場所が属するコンテキストと層。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Place {
    pub context: String,
    pub layer: String,
}

/// 検査範囲に入るコードの一覧と、場所とコンテキストの対応。
#[derive(Debug, Clone, Default)]
pub struct Scope {
    pub root: PathBuf,
    /// 検査範囲に入るファイル（根からの相対パス、/ 区切り、並べ替え済み）
    pub files: Vec<String>,
    contexts: Vec<CodeContext>,
}

impl Scope {
    /// field.yaml の code の include・exclude から、検査範囲に入るファイルを集める。
    pub fn new(root: &Path, code: Option<&FieldCode>) -> Scope {
        let mut s = Scope { root: root.to_path_buf(), ..Default::default() };
        let Some(code) = code else { return s };
        s.contexts = code.contexts.clone();
        let mut all = vec![];
        let skip = |rel: &str| {
            let name = crate::util::base(rel);
            name.starts_with('.') || rel == "spec"
        };
        walk_files(root, &skip, &mut all);
        s.files = all.into_iter().filter(|rel| any_match(&code.include, rel) && !any_match(&code.exclude, rel)).collect();
        s.files.sort();
        s
    }

    /// ファイルが属するコンテキストと層を返す。field.yaml の code.contexts の最初に当てはまったもの。
    pub fn place_of(&self, file: &str) -> Option<Place> {
        self.contexts.iter().find(|c| match_path(&c.r#match, file)).map(|c| Place { context: c.context.clone(), layer: c.layer.clone() })
    }
}

pub fn any_match(patterns: &[String], p: &str) -> bool {
    patterns.iter().any(|pat| match_path(pat, p))
}

/// ファイルの中身のハッシュ値。
pub fn digest(b: &[u8]) -> String {
    format!("sha256:{}", sha256_hex(b))
}

/// 型の項目の観測事実を作る（Go のコード解析は Emitter を使わないので、ここに分けて置く）。
#[allow(clippy::too_many_arguments)]
pub fn type_field_facts(lang: &str, unit: &str, name: &str, src: &str, line: usize, file: &str, digest: &str, observer: &str) -> Vec<Fact> {
    let Some(fs) = fields::read(lang, src, name, line) else { return vec![] };
    let ev = |l: usize| Evidence { origin: fact::ORIGIN_TELESCOPE.into(), source: format!("{file}:{l}"), digest: digest.into(), observer: observer.into() };
    let subject = format!("{unit}.{name}");
    let mut out = vec![Fact::new("component", "code", &subject, "declares_record", vmap! {"name" => name, "lang" => lang, "count" => fs.len() as i64}, ev(line))];
    for f in fs {
        out.push(Fact::new("component", "code", &subject, "declares_field", vmap! {"type" => name, "name" => f.name, "wire" => f.wire}, ev(f.line)));
    }
    out
}

/// コード解析が読まなかった（読めなかった）範囲。未観測として出す。
#[derive(Debug, Clone, PartialEq)]
pub struct Unread {
    pub what: String,
    pub reason: String,
}

/// 受入基準の ID（コメントや文字列に書く形）。
/// 後ろにキーワード（AC-0009-01-SOCKET）があっても読み、核（AC-0009-01）にして出す。
/// 語の境目は ASCII で見る（日本語の文字は語の文字に数えられるので、Unicode で見ると「AC-0001-01の確認」が読めない）。
pub static RE_AC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)AC-[0-9]{4,}-[0-9]{2,}(?:-[A-Z][A-Z0-9]*)*(?-u:\b)").unwrap());

/// 名前に書く形（多くの言語で名前に - は使えないので _ で区切る。例：test_AC_0012_01、TestAC_0012_01）。
/// Java・Python・Rust の関数名は小文字で書くのが普通なので、大文字と小文字を区別しない（例：ac_0012_01_rounds）。
pub static RE_AC_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)AC_?([0-9]{4,})_([0-9]{2,})").unwrap());

/// 文字列と名前から受入基準の ID を集める（重複を除き、並べて返す）。
pub fn ac_ids(name: &str, texts: &[&str]) -> Vec<String> {
    let mut set = std::collections::BTreeSet::new();
    for t in texts {
        for m in RE_AC.find_iter(t) {
            set.insert(crate::spec::id_core(m.as_str()).to_string());
        }
    }
    for m in RE_AC_NAME.captures_iter(name) {
        set.insert(format!("AC-{}-{}", &m[1], &m[2]));
    }
    set.into_iter().collect()
}

struct PendingRel {
    from: String,
    target: String,
    ev: Evidence,
    extra: Vec<(String, Value)>,
}

/// コード解析が観測事実を作るときの共通の部分。
/// 部品（unit）は言語ごとに決める：Java はパッケージのフォルダー、TypeScript・Python はファイル、NetCOBOL はプログラムのファイル、Rust はファイル。
pub struct Emitter<'a> {
    pub lang: String,
    sc: &'a Scope,
    observer: String,
    facts: Vec<Fact>,
    unread: Vec<Unread>,
    units: BTreeMap<String, Place>,
    unmapped: BTreeMap<String, usize>,
    rels: Vec<PendingRel>,
}

impl<'a> Emitter<'a> {
    pub fn new(sc: &'a Scope, lang: &str, tool_version: &str) -> Emitter<'a> {
        Emitter {
            lang: lang.into(),
            sc,
            observer: format!("{lang}-telescope@{tool_version}"),
            facts: vec![],
            unread: vec![],
            units: BTreeMap::new(),
            unmapped: BTreeMap::new(),
            rels: vec![],
        }
    }

    pub fn scope(&self) -> &Scope {
        self.sc
    }

    /// 検査範囲のファイルのうち、拡張子が exts のどれかのもの。
    pub fn files(&self, exts: &[&str]) -> Vec<String> {
        self.sc.files.iter().filter(|f| exts.iter().any(|x| f.to_lowercase().ends_with(x))).cloned().collect()
    }

    /// ファイルを読んで UTF-8 にし、ハッシュ値と一緒に返す。読めなければ未観測に記録して None を返す。
    pub fn read(&mut self, rel: &str, enc: &str) -> Option<(String, String)> {
        let Ok(b) = std::fs::read(join(&self.sc.root, rel)) else {
            self.unread_add(rel, "読めない");
            return None;
        };
        match encoding::decode(&b, enc) {
            Ok(s) => Some((s, digest(&b))),
            Err(e) => {
                self.unread_add(rel, &format!("文字コードを読めない（{e}）"));
                None
            }
        }
    }

    /// 未観測を記録する。
    pub fn unread_add(&mut self, what: &str, reason: &str) {
        self.unread.push(Unread { what: what.into(), reason: reason.into() });
    }

    /// 証拠を作る。
    pub fn ev(&self, file: &str, line: usize, digest: &str) -> Evidence {
        Evidence {
            origin: fact::ORIGIN_TELESCOPE.into(),
            source: format!("{file}:{line}"),
            digest: digest.into(),
            observer: self.observer.clone(),
        }
    }

    /// ファイルがコンテキストに対応しているかを返す。対応していなければ、件数を数える（後で未観測にまとめる）。
    pub fn mapped(&mut self, file: &str) -> Option<Place> {
        let p = self.sc.place_of(file);
        if p.is_none() {
            *self.unmapped.entry(dir(file)).or_default() += 1;
        }
        p
    }

    /// 部品を登録する。同じ部品が違うコンテキスト・層に対応していれば false。
    pub fn unit(&mut self, unit: &str, place: &Place, name: &str, ev: Evidence) -> bool {
        if let Some(prev) = self.units.get(unit) {
            if prev != place {
                let src = ev.source.clone();
                self.unread_add(&src, &format!("同じモジュール {unit} の中で、コンテキストか層の対応が違う"));
                return false;
            }
            return true;
        }
        self.units.insert(unit.into(), place.clone());
        let v = vmap! {"lang" => self.lang, "name" => name, "context" => place.context, "layer" => place.layer};
        self.facts.push(Fact::new("component", "code", unit, "is_unit", v, ev));
        true
    }

    /// 型（クラスなど）の宣言を記録する。
    pub fn type_decl(&mut self, unit: &str, name: &str, place: &Place, ev: Evidence) {
        let v = vmap! {"name" => name, "context" => place.context, "layer" => place.layer, "lang" => self.lang};
        self.facts.push(Fact::new("component", "code", &format!("{unit}.{name}"), "declares_type", v, ev));
    }

    /// 型の項目を読んで記録する（項目を読める言語と型の形だけ）。
    /// 読めた型には declares_record（項目の数）を、項目ごとに declares_field を出す。
    /// 項目を持たない形の型（列挙・別名など）や、項目を読めない言語の型には、何も出さない（法則が未観測にする）。
    pub fn type_fields(&mut self, unit: &str, name: &str, src: &str, line: usize, file: &str, digest: &str) {
        let fs = type_field_facts(&self.lang, unit, name, src, line, file, digest, &self.observer);
        self.facts.extend(fs);
    }

    /// NetCOBOL のプログラムの宣言を記録する（型の無い言語の、名前の照らし合わせに使う）。
    pub fn program(&mut self, unit: &str, name: &str, place: &Place, ev: Evidence) {
        let v = vmap! {"name" => name, "context" => place.context, "layer" => place.layer, "lang" => self.lang};
        self.facts.push(Fact::new("component", "code", &format!("{unit}.{name}"), "declares_program", v, ev));
    }

    /// 依存を記録する。target はリポジトリの中の部品（ファイルかフォルダー）で、finish で行き先のコンテキストを決める。
    pub fn rel(&mut self, from: &str, target: &str, ev: Evidence, extra: Vec<(String, Value)>) {
        self.rels.push(PendingRel { from: from.into(), target: target.into(), ev, extra });
    }

    /// テストと受入基準の結び付きを記録する。
    pub fn test(&mut self, id: &str, test: &str, file: &str, ev: Evidence) {
        let v = vmap! {"test" => test, "file" => file, "lang" => self.lang};
        self.facts.push(Fact::new("trace", "test", id, "tested_by", v, ev));
    }

    /// 外への作用を記録する。
    pub fn effect(&mut self, unit: &str, predicate: &str, v: Value, ev: Evidence) {
        self.facts.push(Fact::new("effect", "data", unit, predicate, v, ev));
    }

    /// 依存の行き先を決め、対応の無いフォルダーを未観測にまとめ、観測事実を返す。
    pub fn finish(mut self) -> (Vec<Fact>, Vec<Unread>) {
        let mut seen = std::collections::BTreeSet::new();
        let rels = std::mem::take(&mut self.rels);
        for r in rels {
            if r.from == r.target {
                continue;
            }
            if !seen.insert(format!("{}→{}", r.from, r.target)) {
                continue;
            }
            let from = self.units.get(&r.from).cloned().unwrap_or_default();
            let mut kv: BTreeMap<String, Value> = BTreeMap::new();
            kv.insert("target".into(), Value::str(&r.target));
            kv.insert("from_context".into(), Value::str(&from.context));
            kv.insert("from_layer".into(), Value::str(&from.layer));
            let to = self.units.get(&r.target).cloned().or_else(|| self.sc.place_of(&r.target));
            if let Some(to) = to {
                kv.insert("to_context".into(), Value::str(&to.context));
                kv.insert("to_layer".into(), Value::str(&to.layer));
            }
            for (k, x) in r.extra {
                kv.insert(k, x);
            }
            self.facts.push(Fact::new("relation", "dependency", &r.from, "depends_on", Value::Obj(kv.into_iter().collect()), r.ev));
        }
        for (d, n) in &self.unmapped {
            self.unread.push(Unread {
                what: format!("{d} の {} のコード（{n} ファイル）", self.lang),
                reason: "コンテキストの対応が無い（field.yaml の code.contexts）".into(),
            });
        }
        fact::sort(&mut self.facts);
        (self.facts, self.unread)
    }
}

/// 文字列 s の位置 off（バイト）が何行目か（1 始まり）を返す。
pub fn line_at(s: &str, off: usize) -> usize {
    let off = off.min(s.len());
    s.as_bytes()[..off].iter().filter(|&&c| c == b'\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_like_go() {
        let cases = [
            ("src/**", "src/a/b.go", true),
            ("src/**", "src", true),
            ("src/**", "test/a.go", false),
            ("src/ordering/domain/**", "src/ordering/domain/order.go", true),
            ("src/ordering/domain/**", "src/ordering/domainx/order.go", false),
            ("src/**/domain/*.go", "src/ordering/domain/order.go", true),
            ("src/**/domain/*.go", "src/domain/order.go", true),
            ("src/cobol/STL*.cbl", "src/cobol/STL001.cbl", true),
            ("src/cobol/STL*.cbl", "src/cobol/sub/STL001.cbl", false),
        ];
        for (pat, p, want) in cases {
            assert_eq!(match_path(pat, p), want, "{pat} {p}");
        }
    }
}

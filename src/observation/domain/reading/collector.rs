//! コード解析が見つけたものを、観測事実と未観測に組み立てる。
//! モジュール（依存と型の単位）は言語ごとに決める：Go と Java はフォルダー、ほかの言語はファイル。

use std::collections::{BTreeMap, BTreeSet};

use super::processes::ProcessStart;
use super::members::Member;
use super::{CodeReading, ReadingInput};
use crate::foundation::domain::json::JsonValue;
use crate::foundation::domain::path::dir;
use crate::json_map;
use crate::observation::domain::acceptance_id::TestedIds;
use crate::observation::domain::code_scope::{CodePlace, CodeScope};
use crate::observation::domain::encoding::decode;
use crate::observation::domain::fact::{Evidence, Fact, FactKind, Origin, SourceLocation, sort_facts};
use crate::observation::domain::source_digest::SourceDigest;
use crate::observation::domain::unobserved::Unobserved;

/// 出典にするソースのファイル。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub path: String,
    pub digest: SourceDigest,
}

/// 型の宣言。line は、型の名前のある行。
pub struct TypeDeclaration<'a> {
    pub name: &'a str,
    pub line: usize,
    /// 型の項目。項目を読めない形の型（列挙・別名など）なら None
    pub members: Option<Vec<Member>>,
}

/// リポジトリの中のモジュールへの依存。行き先のコンテキストは、すべて読み終えてから決める。
struct Dependency {
    from: String,
    target: String,
    evidence: Evidence,
    extra: Vec<(&'static str, JsonValue)>,
}

/// 1 つの言語の観測事実と未観測を集める。
pub struct FactCollector<'a> {
    input: ReadingInput<'a>,
    lang: &'static str,
    facts: Vec<Fact>,
    unobserved: Vec<Unobserved>,
    /// モジュール → コンテキストと層
    modules: BTreeMap<String, CodePlace>,
    /// どのコンテキストにも対応しないフォルダー → ファイルの数
    unmapped: BTreeMap<String, usize>,
    dependencies: Vec<Dependency>,
    /// 起動を加えた、モジュールと名前の組
    processes: BTreeSet<(String, String)>,
}

impl<'a> FactCollector<'a> {
    /// lang は、観測事実の lang の値。
    pub fn new(input: &ReadingInput<'a>, lang: &'static str) -> FactCollector<'a> {
        FactCollector {
            input: *input,
            lang,
            facts: vec![],
            unobserved: vec![],
            modules: BTreeMap::new(),
            unmapped: BTreeMap::new(),
            dependencies: vec![],
            processes: BTreeSet::new(),
        }
    }

    pub fn scope(&self) -> &'a CodeScope {
        self.input.scope
    }

    /// 検査範囲のうち、拡張子が当てはまるもの。拡張子の大文字と小文字は区別しない。
    pub fn paths_with(&self, extensions: &[&str]) -> Vec<&'a str> {
        let matches = |path: &&str| {
            let path = path.to_lowercase();
            extensions.iter().any(|x| path.ends_with(x))
        };
        self.scope().files().iter().map(String::as_str).filter(matches).collect()
    }

    /// 中身をバイト列のまま読む。読めなければ、未観測にして None を返す。
    pub fn read_bytes(&mut self, path: &str) -> Option<(SourceFile, Vec<u8>)> {
        let Some(bytes) = self.input.sources.read(path) else {
            self.unobserved(path, "読めない");
            return None;
        };
        Some((SourceFile { path: path.to_string(), digest: SourceDigest::of(&bytes) }, bytes))
    }

    /// field.yaml の文字コードで読む。読めなければ、未観測にして None を返す。
    pub fn read_text(&mut self, path: &str) -> Option<(SourceFile, String)> {
        let (file, bytes) = self.read_bytes(path)?;
        match decode(&bytes, &self.input.reader.encoding) {
            Ok(text) => Some((file, text)),
            Err(reason) => {
                self.undecodable(path, &reason);
                None
            }
        }
    }

    /// 文字コードを読めないファイルを、未観測にする。
    pub fn undecodable(&mut self, path: &str, reason: &str) {
        self.unobserved(path, format!("文字コードを読めない（{reason}）"));
    }

    pub fn unobserved(&mut self, what: impl Into<String>, reason: impl Into<String>) {
        self.unobserved.push(Unobserved::new(what, reason));
    }

    /// 読み込む先が変数で決まらない書き方を、未観測にする。
    pub fn undecided_target(&mut self, what: String) {
        self.unobserved(what, "読み込む先が変数で、ソースから決まらない");
    }

    /// コンテキストに対応しないファイルを数える。フォルダーごとに 1 件の未観測にまとめる。
    pub fn count_unmapped(&mut self, path: &str) {
        *self.unmapped.entry(dir(path)).or_default() += 1;
    }

    pub fn evidence(&self, file: &SourceFile, line: usize) -> Evidence {
        Evidence {
            origin: Origin::Telescope,
            source: SourceLocation::at(&file.path, line),
            digest: Some(file.digest.clone()),
            observer: format!("{}-telescope@{}", self.lang, self.input.tool_version),
        }
    }

    /// 観測事実を 1 件加える。言語に固有のものに使う。
    pub fn add(&mut self, (kind, axis): (FactKind, &str), subject: &str, predicate: &str, value: JsonValue, evidence: Evidence) {
        self.facts.push(Fact::new(kind, axis, subject, predicate, value, evidence));
    }

    /// 登録したモジュールのコンテキストと層。
    pub fn module_place(&self, module: &str) -> Option<&CodePlace> {
        self.modules.get(module)
    }

    /// モジュールの場所を登録する。初めてなら真を返す。前に別の場所で登録していれば None。
    pub fn register(&mut self, module: &str, place: &CodePlace) -> Option<bool> {
        match self.modules.get(module) {
            None => {
                self.modules.insert(module.to_string(), place.clone());
                Some(true)
            }
            Some(known) if known == place => Some(false),
            Some(_) => None,
        }
    }

    /// モジュールを登録し、初めてなら is_unit を加える。
    /// 同じモジュールの中でコンテキストか層が違えば、未観測にして偽を返す。そのファイルは、続きを読まない。
    pub fn module(&mut self, module: &str, place: &CodePlace, name: &str, file: &SourceFile) -> bool {
        let evidence = self.evidence(file, 1);
        match self.register(module, place) {
            Some(false) => true,
            Some(true) => {
                let value = json_map! {"lang" => self.lang, "name" => name, "context" => place.context, "layer" => place.layer};
                self.add((FactKind::Component, "code"), module, "is_unit", value, evidence);
                true
            }
            None => {
                let reason = format!("同じモジュール {module} の中で、コンテキストか層の対応が違う");
                self.unobserved(evidence.source.as_str(), reason);
                false
            }
        }
    }

    /// 型の宣言と、その項目を加える。
    pub fn type_declared(&mut self, module: &str, place: &CodePlace, file: &SourceFile, declared: TypeDeclaration) {
        let value = json_map! {"name" => declared.name, "context" => place.context, "layer" => place.layer, "lang" => self.lang};
        self.declared(module, "declares_type", value, file, &declared);
        self.members(module, file, declared);
    }

    /// NetCOBOL のプログラムの宣言を加える。型の無い言語で、仕様の名前と照合するのに使う。
    pub fn program_declared(&mut self, module: &str, place: &CodePlace, file: &SourceFile, name: &str, line: usize) {
        let value = json_map! {"name" => name, "context" => place.context, "layer" => place.layer, "lang" => self.lang};
        self.declared(module, "declares_program", value, file, &TypeDeclaration { name, line, members: None });
    }

    pub fn declared(&mut self, module: &str, predicate: &str, value: JsonValue, file: &SourceFile, declared: &TypeDeclaration) {
        let evidence = self.evidence(file, declared.line);
        self.add((FactKind::Component, "code"), &format!("{module}.{}", declared.name), predicate, value, evidence);
    }

    /// 読めた型の項目の数（declares_record）と、項目ごとの名前（declares_field）を加える。
    /// 項目を読めない形の型には、何も加えない。判定が未観測にする。
    pub fn members(&mut self, module: &str, file: &SourceFile, declared: TypeDeclaration) {
        let Some(members) = &declared.members else { return };
        let value = json_map! {"name" => declared.name, "lang" => self.lang, "count" => members.len()};
        self.declared(module, "declares_record", value, file, &declared);
        for member in members {
            let value = json_map! {"type" => declared.name, "name" => member.name, "wire" => member.wire};
            let at = TypeDeclaration { name: declared.name, line: member.line, members: None };
            self.declared(module, "declares_field", value, file, &at);
        }
    }

    /// リポジトリの中のモジュールへの依存を加える。
    pub fn depends_on(&mut self, from: &str, target: &str, file: &SourceFile, line: usize, extra: Vec<(&'static str, JsonValue)>) {
        let evidence = self.evidence(file, line);
        self.dependencies.push(Dependency { from: from.to_string(), target: target.to_string(), evidence, extra });
    }

    /// プロセスを起動する書き方を加える。モジュールと名前の組ごとに、初めの 1 件だけを残す。
    pub fn runs_processes(&mut self, module: &str, file: &SourceFile, starts: Vec<ProcessStart>) {
        for start in starts {
            if !self.processes.insert((module.to_string(), start.name.clone())) {
                continue;
            }
            let mut items = self.dependency_items(module, &start.name, None);
            items.push(("lang", JsonValue::str(self.lang)));
            let evidence = self.evidence(file, start.line);
            self.add((FactKind::Relation, "dependency"), module, "runs_process", JsonValue::sorted_object(items), evidence);
        }
    }

    /// テストと、受入基準（tested_by）・環境契約（confirmed_by）の結び付きを加える。
    pub fn tested(&mut self, ids: &TestedIds, test: &str, file: &SourceFile, line: usize) {
        let acceptance = ids.acceptance.iter().map(|id| (id.as_str(), "tested_by"));
        for (id, predicate) in acceptance.chain(ids.environment.iter().map(|id| (id.as_str(), "confirmed_by"))) {
            let value = json_map! {"test" => test, "file" => file.path, "lang" => self.lang};
            let evidence = self.evidence(file, line);
            self.add((FactKind::Trace, "test"), id, predicate, value, evidence);
        }
    }

    /// 依存の行き先のコンテキストを決め、対応の無いフォルダーを未観測にまとめて、結果を返す。
    /// lang_title は、未観測の文に書く言語の名前。
    pub fn finish(mut self, lang_title: &str) -> CodeReading {
        // 依存元と行き先の組ごとに、初めに読んだ 1 件だけを残す。自分自身への依存は除く
        let mut seen = BTreeSet::new();
        for d in std::mem::take(&mut self.dependencies) {
            if d.from == d.target || !seen.insert((d.from.clone(), d.target.clone())) {
                continue;
            }
            let to = self.module_place(&d.target).cloned().or_else(|| self.scope().place_of(&d.target));
            let mut items = self.dependency_items(&d.from, &d.target, to.as_ref());
            items.extend(d.extra);
            self.add((FactKind::Relation, "dependency"), &d.from, "depends_on", JsonValue::sorted_object(items), d.evidence);
        }
        for (folder, count) in std::mem::take(&mut self.unmapped) {
            let what = format!("{folder} の {lang_title} のコード（{count} ファイル）");
            self.unobserved(what, "コンテキストの対応が無い（field.yaml の code.contexts）");
        }
        sort_facts(&mut self.facts);
        CodeReading { facts: self.facts, unobserved: self.unobserved }
    }

    /// 依存の値に共通の項目。行き先のコンテキストが分からなければ、to_context と to_layer を書かない。
    pub fn dependency_items(&self, from: &str, target: &str, to: Option<&CodePlace>) -> Vec<(&'static str, JsonValue)> {
        let unknown = CodePlace::default();
        let from = self.module_place(from).unwrap_or(&unknown);
        let mut items =
            vec![("target", JsonValue::str(target)), ("from_context", JsonValue::str(&from.context)), ("from_layer", JsonValue::str(&from.layer))];
        if let Some(to) = to {
            items.extend([("to_context", JsonValue::str(&to.context)), ("to_layer", JsonValue::str(&to.layer))]);
        }
        items
    }
}

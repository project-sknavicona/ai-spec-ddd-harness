//! Go のコード解析。モジュールはパッケージ（フォルダー）。
//! 型の参照は `パッケージ名.型名` の並びで見つける。import の名前と同じ名前の変数があっても区別しない。

use std::collections::{BTreeMap, BTreeSet};

use super::collector::{FactCollector, SourceFile, TypeDeclaration};
use super::go_syntax::{GoFile, GoImport, GoReference, parse};
use super::{CodeReading, ReadingInput, members};
use crate::foundation::domain::json::JsonValue;
use crate::foundation::domain::path::dir;
use crate::json_map;
use crate::observation::domain::acceptance_id::{AcceptanceId, ids_in_texts};
use crate::observation::domain::code_scope::CodePlace;
use crate::observation::domain::fact::FactKind;
use crate::observation::domain::unobserved::Unobserved;

/// 検査範囲の Go のファイルを読む。
pub fn read(input: &ReadingInput) -> CodeReading {
    let module = input.sources.read("go.mod").map_or(String::new(), |bytes| module_path(&String::from_utf8_lossy(&bytes)));
    let mut go = GoReading { out: FactCollector::new(input, "go"), module, packages: BTreeMap::new(), sources: vec![] };
    for path in input.scope.files().iter().filter(|path| path.ends_with(".go")) {
        let place = input.scope.place_of(path);
        if place.is_some() || path.ends_with("_test.go") {
            go.file(path, place.as_ref());
        } else {
            go.out.count_unmapped(path);
        }
    }
    let unknown_module = go.module.is_empty() && go.sources.iter().any(|s| !s.imports.is_empty());
    if !go.module.is_empty() {
        go.imports();
        go.type_references();
    }
    let mut reading = go.out.finish("Go");
    if unknown_module {
        reading.unobserved.push(Unobserved::new("Go の import の行き先", "go.mod が無く、リポジトリの中のパッケージを特定できない"));
    }
    reading
}

/// go.mod の module のパス。`module ( … )` の形と、行末のコメントも読む。無ければ空。
fn module_path(go_mod: &str) -> String {
    let unquoted = |text: &str| text.trim_matches(['"', '`']).to_string();
    let mut in_group = false;
    for line in go_mod.strip_prefix('\u{feff}').unwrap_or(go_mod).lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        if in_group && !line.is_empty() {
            return unquoted(line);
        }
        let Some(rest) = line.strip_prefix("module").filter(|r| r.starts_with([' ', '\t', '(', '"', '`'])) else { continue };
        match rest.trim() {
            "(" => in_group = true,
            path => return unquoted(path),
        }
    }
    String::new()
}

#[derive(Default)]
struct GoPackage {
    /// package の名前
    name: String,
    types: BTreeSet<String>,
}

/// 依存を読むファイル。行き先は、すべてのファイルを読んでから決める。
struct GoSource {
    folder: String,
    file: SourceFile,
    imports: Vec<GoImport>,
    references: Vec<GoReference>,
}

struct GoReading<'a> {
    out: FactCollector<'a>,
    /// go.mod の module のパス
    module: String,
    /// フォルダー → パッケージ
    packages: BTreeMap<String, GoPackage>,
    sources: Vec<GoSource>,
}

impl GoReading<'_> {
    /// 1 つのファイルを読む。place が無いテストは、受入基準との結び付きだけを読む。
    fn file(&mut self, path: &str, place: Option<&CodePlace>) {
        let Some((file, bytes)) = self.out.read_bytes(path) else { return };
        let Some(syntax) = std::str::from_utf8(&bytes).ok().and_then(parse) else {
            self.out.unobserved(path, "Go の構文として読めない");
            return;
        };
        if let Some(place) = place {
            let folder = dir(path);
            if !self.package(&folder, place, &syntax, &file) {
                return;
            }
            if !path.ends_with("_test.go") {
                self.declarations(&folder, place, &syntax, &file);
                self.sources.push(GoSource { folder, file, imports: syntax.imports, references: syntax.references });
                return;
            }
        }
        self.tests(&syntax, &file);
    }

    /// パッケージを登録し、初めてなら is_package を加える。前と場所が違えば偽。
    fn package(&mut self, folder: &str, place: &CodePlace, syntax: &GoFile, file: &SourceFile) -> bool {
        match self.out.register(folder, place) {
            Some(false) => true,
            Some(true) => {
                let name = &syntax.package.name;
                self.packages.insert(folder.to_string(), GoPackage { name: name.clone(), types: BTreeSet::new() });
                let value = json_map! {"lang" => "go", "name" => *name, "context" => place.context, "layer" => place.layer};
                let evidence = self.out.evidence(file, syntax.package.line);
                self.out.add((FactKind::Component, "code"), folder, "is_package", value, evidence);
                true
            }
            None => {
                self.out.unobserved(&file.path, format!("同じパッケージ {folder} の中で、コンテキストか層の対応が違う"));
                false
            }
        }
    }

    fn declarations(&mut self, folder: &str, place: &CodePlace, syntax: &GoFile, file: &SourceFile) {
        for t in &syntax.types {
            self.packages.entry(folder.to_string()).or_default().types.insert(t.name.clone());
            // Go の declares_type には lang が無い。加えると ID が変わる
            let value = json_map! {"name" => t.name, "context" => place.context, "layer" => place.layer};
            let declared = TypeDeclaration { name: &t.name, line: t.line, members: members::go::read(&syntax.code, &t.name, t.line) };
            self.out.declared(folder, "declares_type", value, file, &declared);
            self.out.members(folder, file, declared);
        }
    }

    /// 名前が Test で始まる関数と、直前のコメントか名前に書かれた受入基準の ID。
    fn tests(&mut self, syntax: &GoFile, file: &SourceFile) {
        for f in syntax.functions.iter().filter(|f| !f.has_receiver && f.name.starts_with("Test")) {
            let mut ids = ids_in_texts(&[&f.doc]);
            ids.extend(AcceptanceId::in_upper_case_name(&f.name));
            self.out.tested(ids, &f.name, file, f.line);
        }
    }

    /// import のパスが go.mod の module の下なら、そのフォルダー（ルートなら `.`）。
    fn folder_of_import(&self, path: &str) -> Option<String> {
        let rest = path.strip_prefix(&self.module)?;
        match rest.strip_prefix('/') {
            Some("") => Some(".".to_string()),
            Some(folder) => Some(folder.to_string()),
            None => rest.is_empty().then(|| ".".to_string()),
        }
    }

    /// import を、リポジトリの中なら depends_on、外なら imports_external にする。ファイルと行き先の組ごとに 1 件。
    fn imports(&mut self) {
        let mut seen = BTreeSet::new();
        for source in &self.sources {
            for import in &source.imports {
                let folder = self.folder_of_import(&import.path);
                let target = folder.as_ref().unwrap_or(&import.path);
                if !seen.insert((source.file.path.clone(), target.clone())) {
                    continue;
                }
                let place = folder.as_ref().and_then(|f| self.out.module_place(f)).cloned();
                let value = JsonValue::sorted_object(self.out.dependency_items(&source.folder, target, place.as_ref()));
                let predicate = if folder.is_some() { "depends_on" } else { "imports_external" };
                let evidence = self.out.evidence(&source.file, import.line);
                self.out.add((FactKind::Relation, "dependency"), &source.folder, predicate, value, evidence);
            }
        }
    }

    /// 別のパッケージの型の参照。ファイルと型の組ごとに、初めの 1 件。
    fn type_references(&mut self) {
        let mut seen = BTreeSet::new();
        for source in &self.sources {
            let folders = self.names_in(source);
            for reference in &source.references {
                let Some(folder) = folders.get(&reference.package) else { continue };
                if !self.packages.get(folder).is_some_and(|p| p.types.contains(&reference.name)) {
                    continue;
                }
                let target = format!("{folder}.{}", reference.name);
                if !seen.insert((source.file.path.clone(), target.clone())) {
                    continue;
                }
                let mut items = self.out.dependency_items(&source.folder, &target, self.out.module_place(folder));
                items.push(("type", JsonValue::str(&reference.name)));
                let evidence = self.out.evidence(&source.file, reference.line);
                self.out.add((FactKind::Relation, "dependency"), &source.folder, "uses_type", JsonValue::sorted_object(items), evidence);
            }
        }
    }

    /// ファイルの中で使えるパッケージの名前 → フォルダー。
    fn names_in(&self, source: &GoSource) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for import in &source.imports {
            let Some(folder) = self.folder_of_import(&import.path) else { continue };
            let package_name = self.packages.get(&folder).map_or("", |p| &p.name);
            let name = if import.alias.is_empty() { package_name } else { &import.alias };
            if !matches!(name, "" | "_" | ".") {
                out.insert(name.to_string(), folder);
            }
        }
        out
    }
}

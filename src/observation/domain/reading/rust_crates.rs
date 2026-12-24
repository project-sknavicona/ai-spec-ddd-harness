//! Rust のファイルが属するクレートと、パスの行き先のファイル。

use std::collections::{BTreeMap, BTreeSet};

use super::rust_items::{ModuleFile, RustFile};
use super::{folder_of, join_path};
use crate::foundation::domain::path::base;
use crate::observation::domain::source_files::SourceFiles;

/// クレートの根。
#[derive(Debug, Clone, Default)]
pub struct CrateRoot {
    pub name: String,
    /// モジュールのファイルを探し始めるフォルダー（`src` など）
    folder: String,
    /// 根のファイル（`src/lib.rs` など）。複数のテストで共有するモジュールなど、決まらなければ None
    file: Option<String>,
}

/// ファイルの、クレートの中の場所。
#[derive(Debug, Clone, Default)]
pub struct CratePlace {
    /// Cargo.toml から、クレートの根が決まるか。決まらなければ `crate::` のパスを解決できない
    is_known: bool,
    pub root: CrateRoot,
    /// 根からの、ファイルのモジュールのパス
    pub module: Vec<String>,
    /// 同じパッケージの src/lib.rs。`use <パッケージの名前>::…` の行き先。ファイルがそのクレートに属するなら None
    library: Option<CrateRoot>,
}

/// パスの行き先。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    File(String),
    /// 外のクレート。依存にしない
    External,
    /// `crate::` から始まるが、クレートの根が決まらない
    UnknownCrate,
}

/// Cargo.toml を探して、ファイルのクレートを決める。
pub struct Crates<'a> {
    sources: &'a dyn SourceFiles,
    /// フォルダー → いちばん近い Cargo.toml のあるフォルダー
    package_folders: BTreeMap<String, Option<String>>,
}

impl<'a> Crates<'a> {
    pub fn new(sources: &'a dyn SourceFiles) -> Crates<'a> {
        Crates { sources, package_folders: BTreeMap::new() }
    }

    /// folder から上にたどって、最初に Cargo.toml があるフォルダー。案件のルートなら空。
    fn package_folder(&mut self, folder: &str) -> Option<String> {
        if let Some(known) = self.package_folders.get(folder) {
            return known.clone();
        }
        let here = if folder == "." { "" } else { folder };
        let found = if self.sources.is_file(&join_path(&[here, "Cargo.toml"])) {
            Some(here.to_string())
        } else if here.is_empty() {
            None
        } else {
            self.package_folder(&folder_of(here))
        };
        self.package_folders.insert(folder.to_string(), found.clone());
        found
    }

    /// Cargo.toml の `[package]` の name から決めたクレートの名前。無ければフォルダーの名前。
    fn package_name(&self, package: &str) -> String {
        let bytes = self.sources.read(&join_path(&[package, "Cargo.toml"])).unwrap_or_default();
        let mut in_package = false;
        for line in String::from_utf8_lossy(&bytes).lines().map(str::trim) {
            if line.starts_with('[') {
                in_package = line == "[package]";
            } else if let Some((key, value)) = line.split_once('=').filter(|_| in_package)
                && key.trim() == "name"
            {
                return crate_name(value.trim().trim_matches('"').trim_matches('\''));
            }
        }
        if package.is_empty() { "crate".to_string() } else { crate_name(base(package)) }
    }

    /// ファイルのクレートと、その中の場所。
    pub fn place_of(&mut self, path: &str) -> CratePlace {
        let unknown = CrateRoot { name: stem(path), folder: folder_of(path), file: None };
        let unknown = CratePlace { root: unknown, ..CratePlace::default() };
        let Some(package) = self.package_folder(&folder_of(path)) else { return unknown };
        let in_package = if package.is_empty() { path } else { &path[package.len() + 1..] };
        let at = |parts: &str| join_path(&[&package, parts]);
        let root = |name: String, folder: &str, file: Option<String>| CrateRoot { name, folder: at(folder), file };
        let package_name = self.package_name(&package);
        let library = root(package_name.clone(), "src", Some(at("src/lib.rs")));
        let has_library = self.sources.is_file(&at("src/lib.rs"));
        let itself = Some(path.to_string());

        let root = match in_package.split('/').collect::<Vec<_>>().as_slice() {
            ["src", "lib.rs"] => return CratePlace::inside(library, None, path),
            ["src", "main.rs"] => root(package_name, "src", itself),
            ["src", "bin", file] => root(stem(file), "src/bin", itself),
            ["src", "bin", name, ..] => {
                let folder = format!("src/bin/{name}");
                root(crate_name(name), &folder, Some(at(&format!("{folder}/main.rs"))))
            }
            ["src", ..] if has_library => return CratePlace::inside(library, None, path),
            ["src", ..] => return CratePlace::inside(root(package_name, "src", Some(at("src/main.rs"))), None, path),
            [kind @ ("tests" | "benches" | "examples"), file] if file.ends_with(".rs") => root(stem(file), kind, itself),
            [kind @ ("tests" | "benches" | "examples"), name, ..] => {
                let folder = format!("{kind}/{name}");
                let main = at(&format!("{folder}/main.rs"));
                if self.sources.is_file(&main) {
                    root(crate_name(name), &folder, Some(main))
                } else {
                    // 複数のテストのクレートで共有するモジュール（tests/common/mod.rs など）
                    root(kind.to_string(), kind, None)
                }
            }
            ["build.rs"] => return CratePlace::inside(CrateRoot { name: "build_script_build".into(), folder: package.clone(), file: itself }, None, path),
            _ => return unknown,
        };
        CratePlace::inside(root, has_library.then_some(library), path)
    }
}

fn crate_name(name: &str) -> String {
    name.replace('-', "_")
}

fn stem(path: &str) -> String {
    let name = base(path);
    name.strip_suffix(".rs").unwrap_or(name).to_string()
}

/// 検査範囲のファイル。
type Files<'a> = BTreeSet<&'a str>;

impl CrateRoot {
    /// 根からのモジュールのパスのファイル。いちばん長く当てはまるもの。無ければ根のファイル。
    fn file_of(&self, files: &Files, module: &[String]) -> Option<String> {
        let nested = (1..=module.len()).rev().find_map(|n| module_file(files, &self.folder, &module[..n]));
        nested.or_else(|| self.file.clone().filter(|file| files.contains(file.as_str())))
    }
}

/// モジュールのファイル（`a/b.rs` か `a/b/mod.rs`）。
fn module_file(files: &Files, folder: &str, module: &[String]) -> Option<String> {
    let path = join_path(&[folder, &module.join("/")]);
    [format!("{path}.rs"), format!("{path}/mod.rs")].into_iter().find(|c| files.contains(c.as_str()))
}

impl CratePlace {
    fn inside(root: CrateRoot, library: Option<CrateRoot>, path: &str) -> CratePlace {
        let mut module = vec![];
        if root.file.as_deref() != Some(path) {
            let inside = path.strip_prefix(&format!("{}/", root.folder)).unwrap_or(path);
            module = inside.strip_suffix(".rs").unwrap_or(inside).split('/').map(str::to_string).collect();
            module.pop_if(|last| last == "mod");
        }
        CratePlace { is_known: true, root, module, library }
    }

    /// `クレート::a::b` の形の、ファイルのモジュールの名前。
    pub fn full_name(&self) -> String {
        std::iter::once(&self.root.name).chain(&self.module).cloned().collect::<Vec<_>>().join("::")
    }

    /// `mod x;` が読み込むファイル。
    pub fn file_of_declaration(&self, files: &Files, path: &str, declared: &ModuleFile) -> Option<String> {
        if let Some(written) = &declared.path {
            return Some(join_path(&[&folder_of(path), written])).filter(|target| files.contains(target.as_str()));
        }
        let name = std::slice::from_ref(&declared.name);
        module_file(files, &self.root.folder, &[&self.module, &declared.module[..], name].concat())
    }

    /// ファイル rust の、入れ子のモジュール module の中に書いたパスの行き先。
    pub fn resolve(&self, files: &Files, rust: &RustFile, module: &[String], segments: &[String]) -> Resolved {
        let Some((first, rest)) = segments.split_first() else { return Resolved::External };
        let here = [&self.module, module].concat();
        let (root, mut target) = match first.as_str() {
            "crate" if !self.is_known => return Resolved::UnknownCrate,
            "crate" => (&self.root, rest.to_vec()),
            "self" => (&self.root, [&here, rest].concat()),
            "super" => {
                let ups = segments.iter().take_while(|s| *s == "super").count();
                let Some(depth) = here.len().checked_sub(ups) else { return Resolved::External };
                (&self.root, [&here[..depth], &segments[ups..]].concat())
            }
            _ if rust.declared_modules.contains(&(module.to_vec(), first.clone())) => (&self.root, [&here, segments].concat()),
            _ => match self.library.as_ref().filter(|library| library.name == *first) {
                Some(library) => (library, rest.to_vec()),
                None => return Resolved::External,
            },
        };
        // use a::{self} の self は、a そのもの
        target.pop_if(|last| last == "self");
        root.file_of(files, &target).map_or(Resolved::External, Resolved::File)
    }
}

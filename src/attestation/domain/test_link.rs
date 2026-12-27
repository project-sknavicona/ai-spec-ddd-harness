//! 受入基準とテストの結び付き（観測事実 tested_by）と、テストの結果の名前との照合。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;

use super::acceptance_id::AcceptanceId;
use super::outcome::{AcceptanceResult, TestOutcome};
use crate::foundation::domain::path::{base, ext};
use crate::observation::domain::fact::{Fact, FactKind};

/// 受入基準に結び付いた、コードの中のテスト 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestLink {
    /// 仕様に書いた ID。仕様に無い番号なら、テストに書いてあるまま
    pub acceptance: AcceptanceId,
    /// テスト関数の名前（TypeScript は it・test の題、Rust はクレートの中のテストのパス）
    pub test: String,
    /// テストのファイル。同じ名前のテストが複数あるときに絞り込む
    pub file: String,
}

impl TestLink {
    /// テストに書いてある番号を、仕様の ID（キーワードを含む）に直して結び付ける。acceptance は仕様のすべての受入基準。
    pub fn new(acceptance: &[AcceptanceId], number: &str, test: &str, file: &str) -> TestLink {
        let id = acceptance.iter().find(|id| id.number() == number).cloned().unwrap_or_else(|| AcceptanceId::new(number));
        TestLink { acceptance: id, test: test.into(), file: file.into() }
    }

    /// テストの結果 outcomes の中で、このテストに当たる名前。
    pub fn names_in<'a>(&self, outcomes: &'a BTreeMap<String, TestOutcome>) -> Vec<&'a str> {
        self.code().names_in(outcomes)
    }

    fn code(&self) -> CodeTest<'_> {
        CodeTest { test: &self.test, file: &self.file }
    }
}

/// コードの中のテスト 1 件。名前の照合（is_named）は、受入基準と環境契約の結び付きが同じものを使う。
#[derive(Debug, Clone, Copy)]
pub struct CodeTest<'t> {
    pub test: &'t str,
    pub file: &'t str,
}

impl CodeTest<'_> {
    /// テストの結果 outcomes の中で、このテストに当たる名前。
    pub fn names_in<'a>(&self, outcomes: &'a BTreeMap<String, TestOutcome>) -> Vec<&'a str> {
        let found: Vec<&str> = outcomes.keys().map(String::as_str).filter(|name| self.is_named(name)).collect();
        if found.len() < 2 || self.file.is_empty() {
            return found;
        }
        let narrowed = self.in_same_file(&found);
        if narrowed.is_empty() { found } else { narrowed }
    }

    /// 名前が、このテストのものか。
    ///
    /// - go と cargo は、名前がそのまま一致する。cargo は、モジュールのパスの後ろの部分が一致すればよい
    /// - JUnit は「クラス名#テスト名」のテスト名が一致すればよい。引数の表示は除く。前に describe の名前が付いてもよい
    pub fn is_named(&self, name: &str) -> bool {
        if name == self.test {
            return true;
        }
        let test = self.test.trim();
        match name.rsplit_once('#') {
            Some((_, title)) => {
                let title = without_parameters(title);
                title == test || title.ends_with(&format!(" {test}")) || title.ends_with(&format!(">{test}"))
            }
            None => !test.is_empty() && name.ends_with(&format!("::{test}")),
        }
    }

    /// 同じ名前のテストが複数あるときに、テストのファイルから、当たるものに絞る。
    fn in_same_file<'a>(&self, names: &[&'a str]) -> Vec<&'a str> {
        if self.file.ends_with(".rs") {
            let module = rust_module(self.file);
            return names.iter().copied().filter(|name| !module.is_empty() && name.starts_with(&format!("{module}::"))).collect();
        }
        if self.file.ends_with(".go") {
            return in_go_package(self.file.rsplit_once('/').map_or("", |(dir, _)| dir), names);
        }
        let file = base(self.file);
        let stem = file.strip_suffix(ext(file)).unwrap_or(file);
        let stem = stem.strip_suffix(".test").unwrap_or(stem);
        let stem = stem.strip_suffix(".spec").unwrap_or(stem);
        names.iter().copied().filter(|name| !class(name).is_empty() && class(name).contains(stem)).collect()
    }
}

/// 観測事実から、受入基準とテストの結び付きを取り出す。acceptance は仕様のすべての受入基準。
pub fn links_from_facts(facts: &[Fact], acceptance: &[AcceptanceId]) -> Vec<TestLink> {
    let tested = facts.iter().filter(|fact| fact.kind() == FactKind::Trace && fact.predicate() == "tested_by");
    tested.map(|fact| TestLink::new(acceptance, fact.subject(), fact.text("test"), fact.text("file"))).collect()
}

/// パッケージのパスが、テストのフォルダー dir と、後ろから最も長く一致するもの。
/// どれも一致しなければ空。ただし dir が空（ルートのパッケージ）なら、パスが最も短いもの。
fn in_go_package<'a>(dir: &str, names: &[&'a str]) -> Vec<&'a str> {
    let common = |name: &str| class(name).rsplit('/').zip(dir.rsplit('/')).take_while(|(a, b)| a == b).count();
    let longest = names.iter().map(|name| common(name)).max().unwrap_or(0);
    if longest > 0 {
        return names.iter().copied().filter(|name| common(name) == longest).collect();
    }
    let shortest = names.iter().map(|name| class(name).len()).min();
    names.iter().copied().filter(|name| dir.is_empty() && Some(class(name).len()) == shortest).collect()
}

/// 名前の # の前（JUnit のクラス名、Go のパッケージ）。無ければ空。
fn class(name: &str) -> &str {
    name.rsplit_once('#').map_or("", |(class, _)| class)
}

/// 引数の表示（JUnit 5 の `name()`、pytest の `name[case]`）を除いたテスト名。
fn without_parameters(title: &str) -> String {
    static PARAMETERS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\(.*\)|\[.*\])$").expect("引数の表示の正規表現は正しい"));
    PARAMETERS.replace_all(title.trim(), "").trim().to_string()
}

/// Rust のファイルのモジュールのパス（`src/a/b.rs` → `a::b`、`src/a/mod.rs` → `a`、`src/lib.rs` → 空）。
/// tests/ の結合テストは、ファイルごとに別の実行ファイルになるので空。
pub(super) fn rust_module(file: &str) -> String {
    let file = file.replace('\\', "/");
    let Some(path) = file.rsplit_once("/src/").map(|(_, path)| path).or_else(|| file.strip_prefix("src/")) else { return String::new() };
    let mut parts: Vec<&str> = path.strip_suffix(".rs").unwrap_or(path).split('/').collect();
    if parts.last() == Some(&"mod") || matches!(parts[..], ["lib" | "main"]) {
        parts.pop();
    }
    parts.join("::")
}

/// 受入基準ごとの、テストの結果。結び付いたテストが無い受入基準も not_run で残す（INV-0403-WHOLE-ID）。
pub fn acceptance_results(
    acceptance: &[AcceptanceId],
    links: &[TestLink],
    outcomes: &BTreeMap<String, TestOutcome>,
) -> BTreeMap<AcceptanceId, AcceptanceResult> {
    let result = |id: &AcceptanceId| {
        let names = links.iter().filter(|link| link.acceptance == *id).flat_map(|link| link.names_in(outcomes));
        AcceptanceResult::of(names.map(|name| &outcomes[name]))
    };
    acceptance.iter().map(|id| (id.clone(), result(id))).collect()
}

/// 受入基準ごとの、結び付いたテストの名前。結果のあるテストだけを、名前の順に入れる。
pub fn linked_tests(
    acceptance: &[AcceptanceId],
    links: &[TestLink],
    outcomes: &BTreeMap<String, TestOutcome>,
) -> BTreeMap<AcceptanceId, Vec<String>> {
    let names = |id: &AcceptanceId| -> BTreeSet<&str> {
        links.iter().filter(|link| link.acceptance == *id).flat_map(|link| link.names_in(outcomes)).collect()
    };
    let found = acceptance.iter().map(|id| (id.clone(), names(id).into_iter().map(str::to_string).collect::<Vec<_>>()));
    found.filter(|(_, names)| !names.is_empty()).collect()
}

/// 受入基準に結び付いたテストの名前ごとの、テストのファイル。
pub fn test_files(links: &[TestLink], outcomes: &BTreeMap<String, TestOutcome>) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for link in links.iter().filter(|link| !link.file.is_empty()) {
        for name in link.names_in(outcomes) {
            files.entry(name.to_string()).or_insert_with(|| link.file.clone());
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_files_have_module_paths() {
        for (file, module) in [
            ("src/lib.rs", ""),
            ("src/main.rs", ""),
            ("src/a/b.rs", "a::b"),
            ("src/a/mod.rs", "a"),
            ("crates/x/src/a.rs", "a"),
            ("src/a/lib.rs", "a::lib"),
            ("tests/it.rs", ""),
        ] {
            assert_eq!(rust_module(file), module, "{file}");
        }
    }

    #[test]
    fn go_root_package_is_the_shortest() {
        let names = ["ex.com/t#TestX", "ex.com/t/a#TestX"];
        assert_eq!(in_go_package("", &names), ["ex.com/t#TestX"]);
        assert_eq!(in_go_package("a", &names), ["ex.com/t/a#TestX"]);
        assert!(in_go_package("b", &names).is_empty());
    }
}

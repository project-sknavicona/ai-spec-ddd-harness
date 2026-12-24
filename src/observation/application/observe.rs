//! 仕様・コード・目視を読み、観測事実と未観測を集める。

use crate::observation::domain::code_scope::CodeScope;
use crate::observation::domain::fact::{Fact, sort_facts};
use crate::observation::domain::reading::{ReadingInput, reading_of, reads_tests};
use crate::observation::domain::source_files::SourceFiles;
use crate::observation::domain::spec_facts::facts_from_spec;
use crate::observation::domain::unobserved::Unobserved;
use crate::observation::domain::visual_entry::{VisualEntry, read_entries};
use crate::observation::domain::visual_plan::{VisualNeed, visual_plan};
use crate::observation::infrastructure::source_folder::SourceFolder;
use crate::specification::application::load::LoadedSpec;
use crate::specification::domain::field::FieldCode;
use crate::specification::domain::spec::Spec;

/// 観測の結果。判定の入力になる。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObservationResult {
    /// 観測事実。[`sort_facts`] の順
    pub facts: Vec<Fact>,
    /// 読めなかったもの。見つけた順
    pub unobserved: Vec<Unobserved>,
    /// テストを読むコード解析を実行したか
    pub tests_read: bool,
    /// すべての目視（古いものと誤りのあるものを含む）
    pub visual: Vec<VisualEntry>,
}

/// 案件を観測する。tool_version は、実行している sdh のバージョン。
pub fn observe(loaded: &LoadedSpec, tool_version: &str) -> ObservationResult {
    observe_with(&loaded.spec, &SourceFolder::new(&loaded.root), tool_version)
}

/// ソースを読む手段を渡して観測する。
pub fn observe_with(spec: &Spec, sources: &dyn SourceFiles, tool_version: &str) -> ObservationResult {
    let code = spec.field.as_ref().and_then(|f| f.value.code.as_ref());
    let scope = CodeScope::of(code, sources);
    let mut out = ObservationResult { facts: facts_from_spec(spec, tool_version), visual: read_entries(sources), ..ObservationResult::default() };
    out.facts.extend(out.visual.iter().filter_map(|entry| entry.fact_in(&scope)));
    if let Some(code) = code.filter(|code| !code.include.is_empty()) {
        read_code(&mut out, code, &scope, sources, tool_version);
    }
    sort_facts(&mut out.facts);
    out
}

fn read_code(out: &mut ObservationResult, code: &FieldCode, scope: &CodeScope, sources: &dyn SourceFiles, tool_version: &str) {
    if code.readers.is_empty() && !scope.files().is_empty() {
        let what = format!("コード（{}）", code.include.join("・"));
        return out.unobserved.push(Unobserved::new(what, "読み方（field.yaml の code.readers）が決まっていない"));
    }
    for reader in code.readers.iter().filter(|r| r.by == "telescope") {
        let lang = &reader.lang;
        let Some(read) = reading_of(lang) else {
            let reason = format!("{lang} のコード解析は、このバージョンの sdh（{tool_version}）では未実装");
            out.unobserved.push(Unobserved::new(format!("{lang} のコード"), reason));
            continue;
        };
        let reading = read(&ReadingInput { sources, scope, reader, tool_version });
        out.facts.extend(reading.facts);
        out.unobserved.extend(reading.unobserved);
        out.tests_read |= reads_tests(lang);
    }
    let tasks = visual_plan(sources, scope, &code.readers, &out.visual);
    let missing = tasks.into_iter().filter(|task| task.need == VisualNeed::Missing);
    let reason = "目視が無い（読み方が目視の言語）。sdh visual plan で、目視をする部分が分かる";
    out.unobserved.extend(missing.map(|task| Unobserved::new(task.file, reason)));
}

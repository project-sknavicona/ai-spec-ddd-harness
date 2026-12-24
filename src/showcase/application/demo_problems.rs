//! デモの直すべき点。sdh status が表示する。

use super::demo::{DemoState, all_scripts, committed, demo_state};
use crate::showcase::domain::demo_form::form_errors;
use crate::showcase::domain::demo_place::{PRODUCT_SCRIPT, html_of, story_script};
use crate::showcase::domain::demo_script::{DemoKind, DemoScript};
use crate::showcase::domain::demo_source::{LoadedScript, load_script};
use crate::specification::application::load::LoadedSpec;
use crate::specification::domain::spec::Spec;

/// すべての台本の直すべき点を、1 件ずつ文にして返す。無ければ空。VOICEVOX には接続しない。
pub fn demo_problems(loaded: &LoadedSpec) -> Vec<String> {
    all_scripts(&loaded.root).iter().flat_map(|path| problems_of(loaded, path)).collect()
}

fn problems_of(loaded: &LoadedSpec, path: &str) -> Vec<String> {
    let files = loaded.files();
    let source = match load_script(&files, path) {
        Ok(source) => source,
        Err(e) => return vec![e],
    };
    let errors = form_errors(&source.script, path, &loaded.spec, &files);
    if !errors.is_empty() {
        return vec![format!("{path}：{}", errors.join("／"))];
    }
    let old_name = (source.script.kind() == DemoKind::OldProduct).then(|| {
        let story = story_script("<STORY>");
        format!("{path}：製品のデモの旧名です。kind: product にして {PRODUCT_SCRIPT} へ移します（ストーリーごとのデモは {story}）")
    });
    let uncovered = uncovered_stories(&source.script, &loaded.spec);
    let uncovered = (!uncovered.is_empty()).then(|| {
        let stories = uncovered.join("・");
        format!("{path}：製品のデモに、ストーリー {stories} のスライドがありません（スライドの story にストーリーを書き、章にする）")
    });
    let is_initial = source.script.kind() == DemoKind::InitialStory;
    let is_rewritten = is_initial && committed(&loaded.root, path).is_some_and(|content| content != source.content);
    let rewritten = is_rewritten.then(|| format!("{path}：初期版は書き直しません（git checkout HEAD -- {path} で元に戻す）"));
    [old_name, uncovered, rewritten, state_problem(loaded, &source)].into_iter().flatten().collect()
}

fn state_problem(loaded: &LoadedSpec, source: &LoadedScript) -> Option<String> {
    let (path, html) = (&source.path, html_of(&source.path));
    match demo_state(&loaded.root, source, true) {
        DemoState::UpToDate => None,
        DemoState::NoHtml => Some(format!("{html} がありません（sdh demo {path} で作る）")),
        DemoState::Outdated => Some(format!("{html} が台本より古い（sdh demo {path} で再作成する）")),
        DemoState::MissingAudio(count) => Some(format!("{path} の音声が {count} 件ありません（sdh demo {path} で VOICEVOX から作る）")),
    }
}

/// 機能仕様が応えているのに、製品のデモのどのスライドにも出てこないストーリー。
fn uncovered_stories<'a>(script: &DemoScript, spec: &'a Spec) -> Vec<&'a str> {
    if !script.kind().is_product() {
        return vec![];
    }
    let is_covered = |id: &str| script.story == id || script.scenes.iter().any(|scene| scene.story == id);
    let has_feature = |id: &str| spec.features.iter().any(|feature| feature.value.stories.iter().any(|story| story == id));
    let stories = spec.stories.iter().map(|story| story.value.id.as_str());
    stories.filter(|id| has_feature(id) && !is_covered(id)).collect()
}

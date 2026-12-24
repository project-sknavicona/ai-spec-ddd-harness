//! 変更点のデモを、どのストーリーの下に並べるか。

use std::collections::BTreeSet;

use crate::specification::domain::spec::Spec;

/// 変更要求が影響するストーリー。もとになったストーリーを先に、ほかはファイルの順に返す。変更要求が無ければ空。
///
/// impacted は、変更要求の影響範囲に入る仕様の要素の ID（`sdh impact <変更要求>` の仕様の一覧）。計算は verdict が行う。
/// 影響範囲を求められなければ、空を渡す。
pub fn stories_of_change(spec: &Spec, change_id: &str, impacted: &BTreeSet<String>) -> Vec<String> {
    let Some(change) = spec.changes.iter().map(|c| &c.value).find(|c| c.id == change_id) else { return vec![] };
    let is_hit = |id: &String| impacted.contains(id) || change.affects.contains(id);
    let hit_features = spec.features.iter().map(|f| &f.value).filter(|feature| {
        is_hit(&feature.id) || feature.requirements.iter().any(|r| is_hit(&r.id)) || feature.acceptance.iter().any(|a| is_hit(&a.id))
    });
    let hit_stories: BTreeSet<&String> = hit_features.flat_map(|feature| &feature.stories).collect();
    let others = spec.stories.iter().map(|s| &s.value.id).filter(|id| hit_stories.contains(id) && **id != change.story);
    let mut out: Vec<String> = Some(&change.story).filter(|id| !id.is_empty()).into_iter().chain(others).cloned().collect();
    let mut seen = BTreeSet::new();
    out.retain(|id| seen.insert(id.clone()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specification::domain::project_files::FilesInMemory;

    #[test]
    fn own_story_comes_first() {
        let mut files = FilesInMemory::default();
        let mut add = |path: &str, content: &str| files.0.insert(path.to_string(), content.as_bytes().to_vec());
        for id in ["STORY-0001", "STORY-0002", "STORY-0003"] {
            add(&format!("spec/stories/{id}.yaml"), &format!("format: sdh/story@1\nid: {id}\n"));
            let number = &id[6..];
            let feature = format!("format: sdh/feature@1\nid: FEAT-{number}\nstories: [{id}]\nrequirements: [{{ id: REQ-{number}-01 }}]\n");
            add(&format!("spec/features/FEAT-{number}.yaml"), &feature);
        }
        add("spec/changes/CHG-0001.yaml", "format: sdh/change@1\nid: CHG-0001\nstory: STORY-0003\naffects: [FEAT-0002]\n");
        let spec = Spec::read(&files).0;
        let stories = |change: &str, impacted: &[&str]| stories_of_change(&spec, change, &impacted.iter().map(|id| id.to_string()).collect());
        assert_eq!(stories("CHG-0001", &[]), ["STORY-0003", "STORY-0002"]);
        assert_eq!(stories("CHG-0001", &["REQ-0001-01", "FEAT-0003"]), ["STORY-0003", "STORY-0001", "STORY-0002"]);
        assert!(stories("CHG-0009", &["FEAT-0001"]).is_empty());
    }
}

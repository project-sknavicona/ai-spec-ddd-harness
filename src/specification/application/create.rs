//! ひな型と、新しい ID を作る。すでにあるファイルは上書きしない（POL-0202-NO-OVERWRITE）。

use std::path::Path;

use chrono::{DateTime, FixedOffset};

use super::load::LoadedSpec;
use crate::foundation::infrastructure::{clock, files};
use crate::specification::domain::numbering::new_id;
use crate::specification::domain::project_files::ProjectFiles;
use crate::specification::domain::spec::Spec;
use crate::specification::domain::templates::{self, ChangeWords, INIT_FILES, StoryWords};

/// 新しく作る要素。
#[derive(Debug, Clone)]
pub enum NewElement {
    Story(StoryWords),
    Feature,
    Flow,
    Change(ChangeWords),
    Observation,
    /// 設計判断（ADR）
    Decision,
}

impl NewElement {
    /// ID の種類。
    fn id_kind(&self) -> &'static str {
        match self {
            NewElement::Story(_) => "STORY",
            NewElement::Feature => "FEAT",
            NewElement::Flow => "FLOW",
            NewElement::Change(_) => "CHG",
            NewElement::Observation => "OBS",
            NewElement::Decision => "ADR",
        }
    }

    /// 保存するパスと中身。
    fn file(&self, id: &str, spec: &Spec) -> (String, String) {
        match self {
            NewElement::Story(words) => (format!("spec/stories/{id}.yaml"), templates::story(id, words)),
            NewElement::Feature => (format!("spec/features/{id}.yaml"), templates::feature(id)),
            NewElement::Flow => {
                let context = spec.context_map.iter().flat_map(|m| &m.value.contexts).next().map_or("main", |c| &c.name);
                let value_object = spec.models.iter().flat_map(|m| &m.value.value_objects).next().map_or("Money", |v| &v.name);
                (format!("spec/flows/{id}.yaml"), templates::flow(id, context, value_object))
            }
            NewElement::Change(words) => (format!("spec/changes/{id}.yaml"), templates::change(id, words)),
            NewElement::Observation => (format!("spec/observations/{id}.yaml"), templates::observation(id)),
            NewElement::Decision => (format!("spec/decisions/{id}.md"), templates::decision(id, &clock::today())),
        }
    }
}

/// 新しい案件の仕様を作る。1 つ作るごとに、そのパスを on_created に渡す。spec/ があれば Err。
pub fn init(root: &Path, on_created: &mut dyn FnMut(&str)) -> Result<(), String> {
    if root.join("spec").exists() {
        return Err("spec/ はもうあります。上書きしません".into());
    }
    for (path, content) in INIT_FILES {
        write_new(root, path, content)?;
        on_created(path);
    }
    Ok(())
}

/// 新しい ID で要素のひな型を作り、パスを返す。keyword が空でなければ、ID の後ろに付ける。
pub fn create(loaded: &LoadedSpec, element: &NewElement, keyword: &str, now: DateTime<FixedOffset>) -> Result<String, String> {
    let id = unused_id(loaded, element.id_kind(), keyword, now)?;
    let (path, content) = element.file(&id, &loaded.spec);
    write_new(&loaded.root, &path, &content)?;
    Ok(path)
}

/// 種類 kind の新しい ID。ファイルは作らない。keyword が空でなければ、後ろに付ける。
pub fn unused_id(loaded: &LoadedSpec, kind: &str, keyword: &str, now: DateTime<FixedOffset>) -> Result<String, String> {
    let id = new_id(kind, now, &loaded.spec.positions, &loaded.files().matching(&format!("spec/*/{kind}-*")))?;
    Ok(if keyword.is_empty() { id } else { format!("{id}-{keyword}") })
}

fn write_new(root: &Path, path: &str, content: &str) -> Result<(), String> {
    match files::write_if_missing(&files::join(root, path), content) {
        Ok(true) => Ok(()),
        Ok(false) => Err(format!("{path} はもうあります")),
        Err(e) => Err(e.to_string()),
    }
}

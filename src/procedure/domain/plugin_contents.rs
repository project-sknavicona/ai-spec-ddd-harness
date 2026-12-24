//! 実際にあるファイル・見出し・skill・エージェントの一覧。

use std::collections::{BTreeMap, BTreeSet};

use super::document::ProcedureDocument;

/// プラグインに入っているもの。文書が指す先を照合する相手。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginContents {
    /// プラグインのルートからの相対パス。
    files: BTreeSet<String>,
    /// 文書のパスごとの、見出しのリンク先の名前。
    anchors: BTreeMap<String, BTreeSet<String>>,
    /// skill の名前と、人が `/` で呼び出せるか。
    skills: BTreeMap<String, bool>,
    agents: BTreeSet<String>,
}

impl PluginContents {
    /// ファイルの一覧と、その中の文書から作る。
    /// skill の名前は skills/ のフォルダー、エージェントの名前は agents/ のファイルから決める。
    pub fn new(files: impl IntoIterator<Item = String>, documents: &[ProcedureDocument]) -> PluginContents {
        let mut out = PluginContents { files: files.into_iter().collect(), ..Default::default() };
        for doc in documents {
            out.anchors.insert(doc.path.clone(), doc.headings.iter().map(|h| h.anchor.clone()).collect());
            if let Some(skill) = doc.path.strip_prefix("skills/").and_then(|p| p.strip_suffix("/SKILL.md")) {
                let hidden = doc.header().ok().and_then(|h| h.get("user-invocable").map(|v| v.value == "false"));
                out.skills.insert(skill.into(), hidden != Some(true));
            }
            if let Some(agent) = doc.path.strip_prefix("agents/").and_then(|p| p.strip_suffix(".md")) {
                out.agents.insert(agent.into());
            }
        }
        out
    }

    /// ファイルか、ファイルの入っているフォルダーがあるか。
    pub fn has_path(&self, path: &str) -> bool {
        let folder = format!("{}/", path.trim_end_matches('/'));
        (!path.ends_with('/') && self.files.contains(path)) || self.has_prefix(&folder)
    }

    /// prefix で始まるファイルがあるか。
    pub fn has_prefix(&self, prefix: &str) -> bool {
        self.files.range(prefix.to_string()..).next().is_some_and(|f| f.starts_with(prefix))
    }

    pub fn has_anchor(&self, path: &str, anchor: &str) -> bool {
        self.anchors.get(path).is_some_and(|a| a.contains(anchor))
    }

    /// その名前の skill かエージェントがあるか。
    pub fn has_name(&self, name: &str) -> bool {
        self.skills.contains_key(name) || self.agents.contains(name)
    }

    /// 人が `/sdh:<名前>` で呼び出せる skill か。
    pub fn is_user_invocable(&self, name: &str) -> bool {
        self.skills.get(name) == Some(&true)
    }

    pub fn files(&self) -> &BTreeSet<String> {
        &self.files
    }

    pub fn skills(&self) -> &BTreeMap<String, bool> {
        &self.skills
    }

    pub fn agents(&self) -> &BTreeSet<String> {
        &self.agents
    }
}

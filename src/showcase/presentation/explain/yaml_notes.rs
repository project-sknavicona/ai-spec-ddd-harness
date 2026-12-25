//! 仕様の YAML に書いたコメントを、要素の隣に出す補足にする。

use super::multiline::prose_html;
use crate::foundation::domain::yaml_node::{self, Kind, Node};
use crate::showcase::domain::materials::Materials;
use crate::specification::domain::comments::comments_at;

/// ファイル 1 つの、補足を引くための行と YAML の木。
pub struct NotedFile<'a> {
    text: &'a str,
    /// YAML でないか、読めなければ None
    pub tree: Option<Node>,
}

impl<'a> NotedFile<'a> {
    pub fn new(path: &str, text: &'a str) -> NotedFile<'a> {
        let is_yaml = path.ends_with(".yaml") || path.ends_with(".yml");
        NotedFile { text, tree: if is_yaml { yaml_node::parse(text).ok().flatten() } else { None } }
    }

    /// 行のコメント。
    pub fn notes_at(&self, line: usize) -> Vec<String> {
        comments_at(self.text, line)
    }

    /// 項目に付いたコメント。path は項目までの名前と、一覧の中の番号。
    pub fn key_notes(&self, path: &[&str]) -> Vec<String> {
        let line = || {
            let (key, parents) = path.split_last()?;
            let parent = node_at(self.tree.as_ref()?, parents).filter(|node| node.kind == Kind::Map)?;
            parent.pairs().find(|(k, _)| k.value == *key).map(|(k, _)| k.line)
        };
        line().map_or_else(Vec::new, |line| self.notes_at(line))
    }

    /// 一覧の index 番目の要素に付いたコメント。
    pub fn item_notes(&self, path: &[&str], index: usize) -> Vec<String> {
        let list = self.tree.as_ref().and_then(|tree| node_at(tree, path));
        list.and_then(|list| list.content.get(index)).map_or_else(Vec::new, |item| self.notes_at(item.line))
    }

    /// 流れの手順ごとのコメント。手順の前と、手順の中の各項目の行末から集める。
    pub fn step_notes(&self) -> Vec<Vec<String>> {
        let Some(steps) = self.tree.as_ref().and_then(|tree| node_at(tree, &["steps"])) else { return vec![] };
        let notes_of = |step: &Node| {
            let mut notes = self.notes_at(step.line);
            if step.kind == Kind::Map {
                for note in step.pairs().flat_map(|(key, _)| self.notes_at(key.line)) {
                    if !notes.contains(&note) {
                        notes.push(note);
                    }
                }
            }
            notes
        };
        steps.content.iter().map(notes_of).collect()
    }
}

/// 名前と番号で、YAML の木をたどる。
fn node_at<'n>(tree: &'n Node, path: &[&str]) -> Option<&'n Node> {
    path.iter().try_fold(tree, |node, step| match node.kind {
        Kind::Map => node.get(step),
        Kind::Seq => node.content.get(step.parse::<usize>().ok()?),
        _ => None,
    })
}

/// 流れの手順ごとのコメント。
pub fn flow_step_notes(given: &Materials, flow_id: &str) -> Vec<Vec<String>> {
    let flow = given.spec.flows.iter().find(|d| d.value.id == flow_id);
    flow.map_or_else(Vec::new, |d| NotedFile::new(&d.path, &d.text()).step_notes())
}

/// 関係のコメント。
pub fn relation_notes(given: &Materials, id: &str) -> Vec<String> {
    let Some(map) = &given.spec.context_map else { return vec![] };
    let Some(index) = map.value.relations.iter().position(|r| r.id == id) else { return vec![] };
    NotedFile::new(&map.path, &map.text()).item_notes(&["relations"], index)
}

/// コメントの行を、1 つの文にする。
pub fn notes_text(notes: &[String]) -> String {
    let mut text = String::new();
    for line in notes.iter().map(|line| line.trim()).filter(|line| !line.is_empty()) {
        if text.ends_with(|c: char| c.is_ascii_alphanumeric()) && line.starts_with(|c: char| c.is_ascii_alphanumeric()) {
            text.push(' ');
        }
        text.push_str(line);
    }
    text
}

fn marked_notes(notes: &[String], class: &str, mark: &str) -> String {
    let Some((first, rest)) = notes.split_first() else { return String::new() };
    let lines: Vec<String> = std::iter::once(format!("{mark}{first}")).chain(rest.iter().cloned()).collect();
    format!("<div class=\"{class}\">{}</div>", prose_html(&lines))
}

/// 節の補足の囲み。
pub fn notes_html(notes: &[String]) -> String {
    marked_notes(notes, "note", "補足：")
}

/// 表の欄の中の補足。
pub fn inline_notes(notes: &[String]) -> String {
    marked_notes(notes, "inote", "※ ")
}

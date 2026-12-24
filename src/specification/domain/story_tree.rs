//! ストーリーから仕様への関連の木。関連は仕様だけから求める：機能仕様の stories、要求の touches、受入基準の requirement、
//! 変更要求の story と affects。

use std::collections::BTreeSet;

use super::change::Change;
use super::feature::{Feature, Requirement, Touches};
use super::spec::Spec;
use super::story::Story;

/// 要求の文を木に出すときの、最大の文字数。
const MAX_SENTENCE: usize = 40;

/// 木の節。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    /// 要素を見分ける鍵。mermaid では、同じ鍵の節を 1 つにまとめる
    key: String,
    label: String,
    children: Vec<TreeNode>,
}

impl TreeNode {
    fn leaf(key: impl Into<String>, label: impl Into<String>) -> TreeNode {
        TreeNode { key: key.into(), label: label.into(), children: vec![] }
    }

    fn with(mut self, children: Vec<TreeNode>) -> TreeNode {
        self.children = children;
        self
    }

    fn descendants(&self) -> usize {
        self.children.iter().map(|c| 1 + c.descendants()).sum()
    }

    /// 根の子を深さ 1 として、depth より深い節を省く。省いた節の親に、省いた数を添える。0 なら省かない。
    pub fn limited(self, depth: usize) -> TreeNode {
        if depth == 0 { self } else { self.cut(depth) }
    }

    fn cut(mut self, depth: usize) -> TreeNode {
        if depth > 0 {
            self.children = self.children.into_iter().map(|c| c.cut(depth - 1)).collect();
            return self;
        }
        let hidden = self.descendants();
        if hidden > 0 {
            self.label += &format!("（下に {hidden} 件。--depth を増やすと出る）");
        }
        self.children.clear();
        self
    }

    /// 罫線で描いた木。
    pub fn to_text(&self) -> String {
        let mut lines = vec![self.label.clone()];
        self.draw_children("", &mut lines);
        lines.join("\n") + "\n"
    }

    fn draw_children(&self, indent: &str, lines: &mut Vec<String>) {
        for (i, child) in self.children.iter().enumerate() {
            let (branch, next) = if i + 1 == self.children.len() { ("└─ ", "   ") } else { ("├─ ", "│  ") };
            lines.push(format!("{indent}{branch}{}", child.label));
            child.draw_children(&format!("{indent}{next}"), lines);
        }
    }
}

/// 「誰として、何をしたい。なぜなら、…」の 1 文。
pub fn sentence(story: &Story) -> String {
    let title = if story.title.is_empty() { String::new() } else { format!("【{}】", story.title) };
    format!("{title}{}として、{}。なぜなら、{}", story.who, story.want, story.so_that)
}

/// ストーリー 1 つの木。無い ID なら None。
pub fn story_tree(spec: &Spec, id: &str) -> Option<TreeNode> {
    spec.stories.iter().find(|s| s.value.id == id).map(|s| story_node(spec, &s.value))
}

/// すべてのストーリーの木（ファイルの順）。どのストーリーにも関連していない機能仕様と変更要求があれば、最後にまとめて加える。
pub fn all_trees(spec: &Spec) -> Vec<TreeNode> {
    let mut trees: Vec<TreeNode> = spec.stories.iter().map(|s| story_node(spec, &s.value)).collect();
    let features = spec.features.iter().filter(|f| f.value.stories.is_empty()).map(|f| feature_node(spec, &f.value));
    let changes = spec.changes.iter().filter(|c| c.value.story.is_empty()).map(|c| change_node(&c.value));
    let loose: Vec<TreeNode> = features.chain(changes).collect();
    if !loose.is_empty() {
        trees.push(TreeNode::leaf("loose", "ストーリーに関連していないもの").with(loose));
    }
    trees
}

fn story_node(spec: &Spec, story: &Story) -> TreeNode {
    let id = &story.id;
    let features: Vec<&Feature> = spec.features.iter().map(|f| &f.value).filter(|f| f.stories.contains(id)).collect();
    let changes = spec.changes.iter().map(|c| &c.value).filter(|c| c.story == *id);
    let mut children: Vec<TreeNode> = features.iter().map(|f| feature_node(spec, f)).chain(changes.map(change_node)).collect();
    children.extend(summary_node(id, &features));
    if !story.questions.is_empty() {
        children.push(TreeNode::leaf(format!("{id}-q"), format!("人に聞いたこと：{} 件", story.questions.len())));
    }
    if children.is_empty() {
        children.push(TreeNode::leaf(format!("{id}-none"), "（まだ機能仕様・変更要求と関連していない）"));
    }
    TreeNode::leaf(id, format!("ストーリー {id}  {}", sentence(story))).with(children)
}

/// ストーリーの機能仕様が触れる、コンテキストと流れのまとめ。どちらも無ければ None。
fn summary_node(id: &str, features: &[&Feature]) -> Option<TreeNode> {
    let touches: Vec<&Touches> = features.iter().flat_map(|f| &f.requirements).filter_map(|r| r.touches.as_ref()).collect();
    let contexts: BTreeSet<&str> = touches.iter().map(|t| t.context.as_str()).filter(|c| !c.is_empty()).collect();
    let flows: BTreeSet<&str> = touches.iter().flat_map(|t| &t.flows).map(String::as_str).collect();
    let line = |key: &str, title: &str, names: BTreeSet<&str>| {
        (!names.is_empty()).then(|| TreeNode::leaf(format!("{id}-{key}"), format!("{title}：{}", names.into_iter().collect::<Vec<_>>().join("・"))))
    };
    let lines: Vec<TreeNode> = [line("ctx", "コンテキスト", contexts), line("flow", "流れ", flows)].into_iter().flatten().collect();
    (!lines.is_empty()).then(|| TreeNode::leaf(format!("{id}-sum"), "まとめ").with(lines))
}

fn feature_node(spec: &Spec, feature: &Feature) -> TreeNode {
    let requirements = feature.requirements.iter().map(|r| requirement_node(spec, feature, r)).collect();
    TreeNode::leaf(&feature.id, format!("機能 {}  {}", feature.id, feature.title)).with(requirements)
}

fn requirement_node(spec: &Spec, feature: &Feature, requirement: &Requirement) -> TreeNode {
    let acceptance = feature.acceptance.iter().filter(|a| a.requirement == requirement.id);
    let mut children: Vec<TreeNode> = acceptance.map(|a| TreeNode::leaf(&a.id, format!("受入基準 {}", a.id))).collect();
    if let Some(touches) = &requirement.touches {
        children.extend(touches_nodes(spec, touches));
    }
    TreeNode::leaf(&requirement.id, format!("要求 {}  {}", requirement.id, shortened(&requirement.ears))).with(children)
}

fn touches_nodes(spec: &Spec, touches: &Touches) -> Vec<TreeNode> {
    let context = &touches.context;
    let elements: Vec<TreeNode> = touches.elements.iter().map(|e| TreeNode::leaf(format!("el:{context}:{e}"), format!("要素 {e}"))).collect();
    let mut nodes = if context.is_empty() {
        elements
    } else {
        vec![TreeNode::leaf(format!("ctx:{context}"), format!("コンテキスト {context}")).with(elements)]
    };
    nodes.extend(touches.flows.iter().map(|id| {
        let title = spec.flows.iter().find(|f| f.value.id == *id).map(|f| format!("  {}", f.value.title)).unwrap_or_default();
        TreeNode::leaf(format!("flow:{id}"), format!("流れ {id}{title}"))
    }));
    nodes.extend(touches.contracts.iter().map(|c| TreeNode::leaf(format!("con:{c}"), format!("依存する公開契約 {c}"))));
    nodes
}

fn change_node(change: &Change) -> TreeNode {
    let id = &change.id;
    let affects = change.affects.iter().map(|a| TreeNode::leaf(format!("affects:{id}:{a}"), format!("変える要素 {a}"))).collect();
    TreeNode::leaf(id, format!("変更要求 {id}  {}", change.title)).with(affects)
}

/// 長い文を、木で読める長さに切る。空白と改行の並びは、空白 1 つにする。
fn shortened(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(MAX_SENTENCE) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

/// mermaid の flowchart。同じ要素は 1 つの節にまとめるので、ストーリーどうしの重なりも分かる。
pub fn mermaid(trees: &[TreeNode]) -> String {
    let mut chart = Chart::default();
    for tree in trees {
        chart.add(tree);
    }
    let nodes = chart.labels.iter().enumerate().map(|(i, label)| format!("    n{i}[\"{}\"]", label.replace('"', "'")));
    let edges = chart.edges.iter().map(|(from, to)| format!("    n{from} --> n{to}"));
    ["flowchart LR".to_string()].into_iter().chain(nodes).chain(edges).map(|line| line + "\n").collect()
}

#[derive(Default)]
struct Chart {
    keys: Vec<String>,
    labels: Vec<String>,
    edges: BTreeSet<(usize, usize)>,
}

impl Chart {
    /// 節を加え、その番号を返す。
    fn number(&mut self, node: &TreeNode) -> usize {
        self.keys.iter().position(|key| *key == node.key).unwrap_or_else(|| {
            self.keys.push(node.key.clone());
            self.labels.push(node.label.clone());
            self.keys.len() - 1
        })
    }

    fn add(&mut self, node: &TreeNode) {
        let from = self.number(node);
        for child in &node.children {
            let to = self.number(child);
            self.edges.insert((from, to));
            self.add(child);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> TreeNode {
        let a = TreeNode::leaf("a", "A").with(vec![TreeNode::leaf("a1", "A1"), TreeNode::leaf("a2", "A2")]);
        TreeNode::leaf("s", "S").with(vec![a, TreeNode::leaf("b", "B")])
    }

    #[test]
    fn draws_and_limits() {
        assert_eq!(sample().to_text(), "S\n├─ A\n│  ├─ A1\n│  └─ A2\n└─ B\n");
        assert_eq!(sample().limited(1).to_text(), "S\n├─ A（下に 2 件。--depth を増やすと出る）\n└─ B\n");
        assert_eq!(sample().limited(0), sample());
    }

    #[test]
    fn shortens_long_sentences() {
        assert_eq!(shortened(&"あ".repeat(41)), format!("{}…", "あ".repeat(40)));
        assert_eq!(shortened(" 短い\n 文 "), "短い 文");
        assert_eq!(shortened(&"あ".repeat(40)), "あ".repeat(40));
    }

    #[test]
    fn chart_merges_the_same_key() {
        let story = |key: &str| TreeNode::leaf(key, key).with(vec![TreeNode::leaf("ctx:x", "\"x\"")]);
        let chart = mermaid(&[story("s1"), story("s2")]);
        assert_eq!(chart, "flowchart LR\n    n0[\"s1\"]\n    n1[\"'x'\"]\n    n2[\"s2\"]\n    n0 --> n1\n    n2 --> n1\n");
    }
}

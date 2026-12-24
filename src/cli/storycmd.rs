//! sdh story：ストーリーの一覧と、ストーリーから仕様へのつながりの木。
//! つながりは仕様だけから求める：機能仕様の stories、要求の touches（コンテキスト・要素・流れ）、受入基準の requirement、
//! 変更要求の story と affects。入力だけで決まる（同じ仕様なら同じ木）。

use std::collections::BTreeSet;

use super::flags::Flags;
use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, Io, report_err, root_of};
use crate::spec::{self, Feature, Spec, Story};

/// 木の 1 つの節。
struct Node {
    label: String,
    /// mermaid で使う節の名前（同じ要素は同じ名前）
    key: String,
    children: Vec<Node>,
}

impl Node {
    fn new(key: impl Into<String>, label: impl Into<String>) -> Node {
        Node { key: key.into(), label: label.into(), children: vec![] }
    }
}

pub fn cmd_story(args: &[String], io: &mut Io) -> i32 {
    let (sub, rest) = match args.first().map(String::as_str) {
        Some("list") => ("list", &args[1..]),
        Some("tree") => ("tree", &args[1..]),
        _ => ("list", args),
    };
    let mut fs = Flags::new(&format!("story {sub}"));
    fs.string("root", ".", "リポジトリの根")
        .string("format", "text", "出力の形（text・mermaid。mermaid は tree のときだけ）")
        .int("depth", 0, "木の深さ（1：ストーリーと機能・変更要求まで、2：要求まで、3：受入基準・コンテキストまで。0 は全部）");
    if !fs.parse(rest, io.stderr) {
        return EXIT_USAGE;
    }
    let format = fs.str("format");
    let depth = fs.int_value("depth");
    if depth < 0 {
        let _ = writeln!(io.stderr, "--depth は 0 以上です");
        return EXIT_USAGE;
    }
    if format != "text" && format != "mermaid" {
        let _ = writeln!(io.stderr, "--format は text か mermaid です");
        return EXIT_USAGE;
    }
    let s = match spec::load(&root_of(&fs)) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    if sub == "list" {
        if !fs.args().is_empty() {
            let _ = writeln!(io.stderr, "使い方: sdh story [list]　／　sdh story tree [<STORY-…>] [--format text|mermaid]");
            return EXIT_USAGE;
        }
        if s.stories.is_empty() {
            let _ = writeln!(io.stdout, "ストーリーはまだありません（sdh new story で作る）");
            return EXIT_OK;
        }
        for st in &s.stories {
            let _ = writeln!(io.stdout, "{}  {}", st.value.id, sentence(&st.value));
        }
        return EXIT_OK;
    }
    let want: Vec<&String> = fs.args().iter().collect();
    for w in &want {
        if !s.stories.iter().any(|x| &&x.value.id == w) {
            let _ = writeln!(io.stderr, "ストーリー {w} はありません");
            return EXIT_FAIL;
        }
    }
    let mut roots: Vec<Node> = s.stories.iter().filter(|x| want.is_empty() || want.contains(&&x.value.id)).map(|x| story_node(&s, &x.value)).collect();
    if want.is_empty() {
        // どのストーリーにもつながっていない機能仕様・変更要求も、木の外に出しておく（つなぎ忘れに気づけるように）
        let mut loose = Node::new("loose", "ストーリーに関連していないもの");
        for f in s.features.iter().filter(|f| f.value.stories.is_empty()) {
            loose.children.push(feature_node(&s, &f.value));
        }
        for c in s.changes.iter().filter(|c| c.value.story.is_empty()) {
            loose.children.push(change_node(&c.value));
        }
        if !loose.children.is_empty() {
            roots.push(loose);
        }
    }
    if roots.is_empty() {
        let _ = writeln!(io.stdout, "ストーリーはまだありません（sdh new story で作る）");
        return EXIT_OK;
    }
    if depth > 0 {
        for r in &mut roots {
            prune(r, depth as usize);
        }
    }
    if format == "mermaid" {
        let _ = write!(io.stdout, "{}", mermaid(&roots));
    } else {
        for r in &roots {
            let _ = write!(io.stdout, "{}", text_tree(r));
        }
    }
    EXIT_OK
}

/// ストーリー 1 つのつながりの木を、文字で返す（sdh explain のストーリーのページが使う）。depth が 0 なら全部。
pub fn tree_text(s: &Spec, id: &str, depth: usize) -> Option<String> {
    let st = s.stories.iter().find(|x| x.value.id == id)?;
    let mut n = story_node(s, &st.value);
    if depth > 0 {
        prune(&mut n, depth);
    }
    Some(text_tree(&n))
}

/// 「誰として、何をしたい。なぜなら、…」の 1 文。
fn sentence(st: &Story) -> String {
    let title = if st.title.is_empty() { String::new() } else { format!("【{}】", st.title) };
    format!("{title}{}として、{}。なぜなら、{}", st.who, st.want, st.so_that)
}

fn story_node(s: &Spec, st: &Story) -> Node {
    let mut n = Node::new(&st.id, format!("ストーリー {}  {}", st.id, sentence(st)));
    for f in s.features.iter().filter(|f| f.value.stories.contains(&st.id)) {
        n.children.push(feature_node(s, &f.value));
    }
    for c in s.changes.iter().filter(|c| c.value.story == st.id) {
        n.children.push(change_node(&c.value));
    }
    // つながるコンテキストと流れのまとめ（機能仕様の touches から）
    let mut ctxs = BTreeSet::new();
    let mut flows = BTreeSet::new();
    for f in s.features.iter().filter(|f| f.value.stories.contains(&st.id)) {
        for r in &f.value.requirements {
            if let Some(t) = &r.touches {
                if !t.context.is_empty() {
                    ctxs.insert(t.context.clone());
                }
                flows.extend(t.flows.iter().cloned());
            }
        }
    }
    if !ctxs.is_empty() || !flows.is_empty() {
        let mut sum = Node::new(format!("{}-sum", st.id), "まとめ");
        if !ctxs.is_empty() {
            sum.children.push(Node::new(format!("{}-ctx", st.id), format!("コンテキスト：{}", ctxs.into_iter().collect::<Vec<_>>().join("・"))));
        }
        if !flows.is_empty() {
            sum.children.push(Node::new(format!("{}-flow", st.id), format!("流れ：{}", flows.into_iter().collect::<Vec<_>>().join("・"))));
        }
        n.children.push(sum);
    }
    if !st.questions.is_empty() {
        n.children.push(Node::new(format!("{}-q", st.id), format!("人に聞いたこと：{} 件", st.questions.len())));
    }
    if n.children.is_empty() {
        n.children.push(Node::new(format!("{}-none", st.id), "（まだ機能仕様・変更要求と関連していない）"));
    }
    n
}

fn feature_node(s: &Spec, f: &Feature) -> Node {
    let mut n = Node::new(&f.id, format!("機能 {}  {}", f.id, f.title));
    for r in &f.requirements {
        let mut rn = Node::new(&r.id, format!("要求 {}  {}", r.id, short(&r.ears)));
        for a in f.acceptance.iter().filter(|a| a.requirement == r.id) {
            rn.children.push(Node::new(&a.id, format!("受入基準 {}", a.id)));
        }
        if let Some(t) = &r.touches {
            if !t.context.is_empty() {
                let mut cn = Node::new(format!("ctx:{}", t.context), format!("コンテキスト {}", t.context));
                for e in &t.elements {
                    cn.children.push(Node::new(format!("el:{}:{e}", t.context), format!("要素 {e}")));
                }
                rn.children.push(cn);
            } else {
                for e in &t.elements {
                    rn.children.push(Node::new(format!("el::{e}"), format!("要素 {e}")));
                }
            }
            for fl in &t.flows {
                let title = s.flows.iter().find(|x| &x.value.id == fl).map(|x| format!("  {}", x.value.title)).unwrap_or_default();
                rn.children.push(Node::new(format!("flow:{fl}"), format!("流れ {fl}{title}")));
            }
            for c in &t.contracts {
                rn.children.push(Node::new(format!("con:{c}"), format!("依存する公開契約 {c}")));
            }
        }
        n.children.push(rn);
    }
    n
}

/// 長い文（要求の EARS など）を、木で読める長さに切る。
fn short(s: &str) -> String {
    const MAX: usize = 40;
    let t: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= MAX { t } else { format!("{}…", t.chars().take(MAX).collect::<String>()) }
}

/// 木を depth の深さで切る（根の子が深さ 1）。切った節には、下にいくつあるかを添える。
fn prune(n: &mut Node, depth: usize) {
    fn count(n: &Node) -> usize {
        n.children.iter().map(|c| 1 + count(c)).sum()
    }
    if depth == 0 {
        let hidden = count(n);
        if hidden > 0 {
            n.label += &format!("（下に {hidden} 件。--depth を増やすと出る）");
        }
        n.children.clear();
        return;
    }
    for c in &mut n.children {
        prune(c, depth - 1);
    }
}

fn change_node(c: &spec::Change) -> Node {
    let mut n = Node::new(&c.id, format!("変更要求 {}  {}", c.id, c.title));
    for a in &c.affects {
        n.children.push(Node::new(format!("affects:{}:{a}", c.id), format!("変える要素 {a}")));
    }
    n
}

fn text_tree(root: &Node) -> String {
    let mut out = format!("{}\n", root.label);
    fn walk(n: &Node, prefix: &str, out: &mut String) {
        for (i, c) in n.children.iter().enumerate() {
            let last = i + 1 == n.children.len();
            out.push_str(&format!("{prefix}{}{}\n", if last { "└─ " } else { "├─ " }, c.label));
            walk(c, &format!("{prefix}{}", if last { "   " } else { "│  " }), out);
        }
    }
    walk(root, "", &mut out);
    out
}

/// mermaid の flowchart。同じ要素（コンテキスト・流れなど）は 1 つの節にまとめるので、ストーリーどうしの重なりも見える。
fn mermaid(roots: &[Node]) -> String {
    let mut ids: Vec<String> = vec![];
    let mut lines: Vec<String> = vec!["flowchart LR".into()];
    let mut edges: BTreeSet<(usize, usize)> = BTreeSet::new();
    fn id_of(ids: &mut Vec<String>, lines: &mut Vec<String>, n: &Node) -> usize {
        if let Some(i) = ids.iter().position(|k| k == &n.key) {
            return i;
        }
        ids.push(n.key.clone());
        let i = ids.len() - 1;
        let label = n.label.replace('"', "'");
        lines.push(format!("    n{i}[\"{label}\"]"));
        i
    }
    fn walk(n: &Node, ids: &mut Vec<String>, lines: &mut Vec<String>, edges: &mut BTreeSet<(usize, usize)>) {
        let a = id_of(ids, lines, n);
        for c in &n.children {
            let b = id_of(ids, lines, c);
            edges.insert((a, b));
            walk(c, ids, lines, edges);
        }
    }
    for r in roots {
        walk(r, &mut ids, &mut lines, &mut edges);
    }
    for (a, b) in edges {
        lines.push(format!("    n{a} --> n{b}"));
    }
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_and_short() {
        let mut r = Node::new("s", "S");
        let mut a = Node::new("a", "A");
        a.children.push(Node::new("a1", "A1"));
        a.children.push(Node::new("a2", "A2"));
        r.children.push(a);
        prune(&mut r, 1);
        assert_eq!(text_tree(&r), "S\n└─ A（下に 2 件。--depth を増やすと出る）\n");
        assert_eq!(short(&"あ".repeat(45)), format!("{}…", "あ".repeat(40)));
        assert_eq!(short("短い"), "短い");
    }

    #[test]
    fn tree_draws_branches() {
        let mut r = Node::new("s", "S");
        let mut a = Node::new("a", "A");
        a.children.push(Node::new("a1", "A1"));
        r.children.push(a);
        r.children.push(Node::new("b", "B"));
        assert_eq!(text_tree(&r), "S\n├─ A\n│  └─ A1\n└─ B\n");
    }

    // 同じ要素は、mermaid では 1 つの節にまとめる。
    #[test]
    fn mermaid_merges_same_keys() {
        let mut r1 = Node::new("s1", "S1");
        r1.children.push(Node::new("ctx:x", "コンテキスト x"));
        let mut r2 = Node::new("s2", "S2");
        r2.children.push(Node::new("ctx:x", "コンテキスト x"));
        let m = mermaid(&[r1, r2]);
        assert_eq!(m.matches("コンテキスト x").count(), 1, "{m}");
        assert!(m.contains("n0 --> n1") && m.contains("n2 --> n1"), "{m}");
    }
}

//! YAML を、行番号つきの木として読む（POL-0103-LINE-NUMBER）。
//! 別名（*）は値に展開せず、[`Kind::Alias`] のまま残す。

use yaml_rust2::parser::{Event, MarkedEventReceiver, Parser, Tag};
use yaml_rust2::scanner::{Marker, TScalarStyle};

use super::yaml_scalar::{resolve_bool, resolve_float, resolve_int};

/// 要素の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Scalar,
    Seq,
    Map,
    /// 別名（*）。指す先の値は持たない。
    Alias,
}

/// YAML の要素 1 つ。
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub kind: Kind,
    /// 1 から数える行。
    pub line: usize,
    /// スカラーの値。引用符は除いてある。
    pub value: String,
    /// 引用符の無いスカラーか。
    pub plain: bool,
    /// 書いてある型（例 `!!str`）。
    pub tag: Option<String>,
    /// 一覧の要素か、表のキーと値（交互に入る）。
    pub content: Vec<Node>,
}

impl Node {
    fn new(kind: Kind, line: usize, tag: Option<Tag>) -> Node {
        Node { kind, line, value: String::new(), plain: true, tag: tag.map(tag_text), content: vec![] }
    }

    /// 値が無い（空・`~`・`null` か、`!!null` の印がある）か。
    pub fn is_null(&self) -> bool {
        if self.kind != Kind::Scalar {
            return false;
        }
        match &self.tag {
            Some(t) => t == "!!null" || t == "tag:yaml.org,2002:null",
            None => self.plain && matches!(self.value.as_str(), "" | "~" | "null" | "Null" | "NULL"),
        }
    }

    /// 表のキーと値の組を、書いてある順に返す。
    pub fn pairs(&self) -> impl Iterator<Item = (&Node, &Node)> {
        self.content.as_chunks::<2>().0.iter().map(|[key, value]| (key, value))
    }

    /// 表から値を引く。同じキーが 2 つあれば、先のものを返す。表でなければ None。
    pub fn get(&self, key: &str) -> Option<&Node> {
        if self.kind != Kind::Map {
            return None;
        }
        self.pairs().find(|(k, _)| k.value == key).map(|(_, v)| v)
    }

    /// 型の名前（`!!str`・`!!int`・`!!map` など）。型の誤りのメッセージに使う。
    pub fn type_name(&self) -> &'static str {
        match self.kind {
            Kind::Seq => "!!seq",
            Kind::Map => "!!map",
            Kind::Alias => "!!alias",
            Kind::Scalar if self.is_null() => "!!null",
            Kind::Scalar if !self.plain => "!!str",
            Kind::Scalar if resolve_int(&self.value).is_some() => "!!int",
            Kind::Scalar if resolve_float(&self.value).is_some() => "!!float",
            Kind::Scalar if resolve_bool(&self.value).is_some() => "!!bool",
            Kind::Scalar => "!!str",
        }
    }
}

/// YAML を読み、最初の文書の一番上の要素を返す。中身が無ければ None。
/// 先頭の BOM は読み飛ばす。誤りは「line 3: …」の形の文になる。
pub fn parse(src: &str) -> Result<Option<Node>, String> {
    let mut b = TreeBuilder::default();
    Parser::new_from_str(without_bom(src)).load(&mut b, false).map_err(|e| format!("line {}: {}", e.marker().line(), e.info()))?;
    Ok(b.first_document)
}

/// Markdown の先頭の、`---` の行で囲んだ YAML を返す（囲む行は含まない。改行は LF に直す）。
/// 1 行目が `---` でないか、閉じる `---` が無ければ None。
pub fn front_matter(src: &str) -> Option<String> {
    let mut lines = without_bom(src).split('\n').map(|l| l.trim_end_matches('\r'));
    if lines.next()? != "---" {
        return None;
    }
    let mut out = vec![];
    for line in lines {
        if line == "---" {
            return Some(out.join("\n"));
        }
        out.push(line);
    }
    None
}

/// Windows のエディターが先頭に付ける印（BOM）を除く。
fn without_bom(src: &str) -> &str {
    src.strip_prefix('\u{feff}').unwrap_or(src)
}

fn tag_text(t: Tag) -> String {
    let handle = if t.handle == "tag:yaml.org,2002:" { "!!" } else { &t.handle };
    format!("{handle}{}", t.suffix)
}

/// 読み取りの通知を受けて、木を組み立てる。
#[derive(Default)]
struct TreeBuilder {
    /// 閉じていない一覧と表。
    open: Vec<Node>,
    first_document: Option<Node>,
}

impl TreeBuilder {
    fn add(&mut self, n: Node) {
        match self.open.last_mut() {
            Some(parent) => parent.content.push(n),
            None => {
                self.first_document.get_or_insert(n);
            }
        }
    }
}

impl MarkedEventReceiver for TreeBuilder {
    fn on_event(&mut self, ev: Event, mark: Marker) {
        let line = mark.line();
        match ev {
            Event::Scalar(value, style, _, tag) => {
                let plain = style == TScalarStyle::Plain;
                self.add(Node { value, plain, ..Node::new(Kind::Scalar, line, tag) });
            }
            Event::Alias(_) => self.add(Node::new(Kind::Alias, line, None)),
            Event::SequenceStart(_, tag) => self.open.push(Node::new(Kind::Seq, line, tag)),
            Event::MappingStart(_, tag) => self.open.push(Node::new(Kind::Map, line, tag)),
            Event::SequenceEnd | Event::MappingEnd => {
                let Some(mut n) = self.open.pop() else { return };
                // 表の行は、最初のキーの行に合わせる
                if n.kind == Kind::Map
                    && let Some(first) = n.content.first()
                {
                    n.line = n.line.max(first.line);
                }
                self.add(n);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alias_is_kept_as_alias() {
        let n = parse("a: &x 1\nb: *x\n").unwrap().unwrap();
        assert_eq!(n.get("b").unwrap().kind, Kind::Alias);
        assert_eq!(n.get("b").unwrap().line, 2);
        assert_eq!(n.get("b").unwrap().type_name(), "!!alias");
    }

    #[test]
    fn empty_and_broken_sources() {
        assert_eq!(parse(""), Ok(None));
        assert_eq!(parse("# だけ\n"), Ok(None));
        assert!(parse("a: [1\nb: 2\n").unwrap_err().starts_with("line "));
    }

    #[test]
    fn tags_decide_null() {
        let n = parse("a: !!null x\nb: !!str null\nc: 'null'\nd:\n").unwrap().unwrap();
        let null = |k: &str| n.get(k).unwrap().is_null();
        assert_eq!((null("a"), null("b"), null("c"), null("d")), (true, false, false, true));
    }

    #[test]
    fn front_matter_needs_both_fences() {
        assert_eq!(front_matter("\u{feff}---\r\na: 1\r\n---\r\nbody"), Some("a: 1".into()));
        assert_eq!(front_matter("# ADR\n---\na: 1\n---\n"), None);
        assert_eq!(front_matter("---\na: 1\n"), None);
    }
}

//! 手順の文書 1 つ。Markdown から、検査に使う部分（コード・リンク・見出し・表）を取り出す。

use std::sync::LazyLock;

use regex::Regex;

use crate::foundation::domain::yaml_node::{self, Node};

/// 文書の中の位置の付いた文字列。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// 1 から数える行。
    pub line: usize,
    pub text: String,
}

/// コードブロック 1 つ。行は、囲みの字下げを除いてある。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodeBlock {
    pub lines: Vec<Located>,
}

/// 見出し 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub line: usize,
    pub level: usize,
    pub title: String,
    /// `#` の右に書くリンク先の名前。GitHub と同じ変換をしたもの。
    pub anchor: String,
}

/// 手順の文書（README.md・docs/ の文書・SKILL.md・エージェント）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcedureDocument {
    /// プラグインのルートからの相対パス（`/` 区切り）。
    pub path: String,
    pub text: String,
    pub blocks: Vec<CodeBlock>,
    pub inline_codes: Vec<Located>,
    pub headings: Vec<Heading>,
    /// コードブロックを除き、インラインコードの内容を空白にした行。
    prose: Vec<Located>,
}

impl ProcedureDocument {
    /// 文書を読む。Markdown に誤りがあっても、読めるところまで読む。
    pub fn parse(path: &str, text: &str) -> ProcedureDocument {
        let mut doc = ProcedureDocument { path: path.into(), text: text.into(), blocks: vec![], inline_codes: vec![], headings: vec![], prose: vec![] };
        let mut fence: Option<Fence> = None;
        let mut paragraph: Vec<Located> = vec![];
        for (i, line) in text.lines().enumerate() {
            let line = Located { line: i + 1, text: line.into() };
            if let Some(open) = &fence {
                if open.is_closed_by(&line.text) {
                    fence = None;
                } else if let Some(block) = doc.blocks.last_mut() {
                    block.lines.push(Located { line: line.line, text: open.unindent(&line.text).into() });
                }
                continue;
            }
            fence = Fence::open(&line.text);
            if fence.is_some() || starts_new_part(&line.text) {
                doc.add_paragraph(std::mem::take(&mut paragraph));
            }
            match fence {
                Some(_) => doc.blocks.push(CodeBlock::default()),
                None => paragraph.push(line),
            }
        }
        doc.add_paragraph(paragraph);
        doc
    }

    /// バッククォートを付けずに文の中へ書いた、docs/ の文書のパス。リンクの行き先は含めない。
    pub fn plain_doc_paths(&self) -> Vec<Located> {
        static PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[^\w./(-])(docs/[\w./-]+\.md)").unwrap());
        let in_line = |line: &Located| PATH.captures_iter(&line.text).map(|found| Located { line: line.line, text: found[1].into() }).collect::<Vec<_>>();
        self.prose.iter().flat_map(in_line).collect()
    }

    /// 先頭の YAML（`---` で囲んだ部分）。無いか、YAML として読めなければ Err。
    pub fn header(&self) -> Result<Node, String> {
        let source = yaml_node::front_matter(&self.text).ok_or("先頭に --- で囲んだ YAML がありません")?;
        yaml_node::parse(&source)?.ok_or_else(|| "先頭の YAML が空です".into())
    }

    /// 先頭の YAML を除いた本文の、最初の行の番号。
    pub fn body_line(&self) -> usize {
        yaml_node::front_matter(&self.text).map_or(1, |yaml| if yaml.is_empty() { 3 } else { yaml.split('\n').count() + 3 })
    }

    /// リンク先（`[文](先)`・`![文](先)` と、HTML の src・href）。
    pub fn links(&self) -> Vec<Located> {
        static LINK: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r#"\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)|\b(?:src|href)="([^"]+)""#).expect("正規表現"));
        let mut out = vec![];
        for l in &self.prose {
            out.extend(LINK.captures_iter(&l.text).filter_map(|c| c.get(1).or(c.get(2))).map(|m| Located { line: l.line, text: m.as_str().into() }));
        }
        out
    }

    /// コードの書式で書いてあるものを、シェルの 1 行ごとに返す。行の終わりの `\` は次の行に続ける。
    pub fn code_lines(&self) -> Vec<Located> {
        let mut out = self.inline_codes.clone();
        for block in &self.blocks {
            let mut continued = false;
            for l in &block.lines {
                let (text, more) = match l.text.strip_suffix('\\') {
                    Some(t) => (t, true),
                    None => (l.text.as_str(), false),
                };
                match out.last_mut().filter(|_| continued) {
                    Some(joined) => joined.text.push_str(text),
                    None => out.push(Located { line: l.line, text: text.into() }),
                }
                continued = more;
            }
        }
        out.sort_by_key(|l| l.line);
        out
    }

    /// 見出し title の節にある表の、行ごとのセル（見出しの行と区切りの行を含む）。
    pub fn table_rows(&self, title: &str) -> Vec<Vec<String>> {
        let Some(start) = self.headings.iter().find(|h| h.title == title) else { return vec![] };
        let end = self.headings.iter().find(|h| h.line > start.line && h.level <= start.level).map_or(usize::MAX, |h| h.line);
        let lines = self.text.lines().enumerate().map(|(i, l)| (i + 1, l.trim()));
        let rows = lines.filter(|(no, l)| *no > start.line && *no < end && l.starts_with('|'));
        rows.map(|(_, l)| l.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect()).collect()
    }

    /// 段落からインラインコードを取り出し、残りを文として加える。
    fn add_paragraph(&mut self, lines: Vec<Located>) {
        let Some(first) = lines.first() else { return };
        if let Some((level, title)) = heading(&first.text) {
            let same = |h: &&Heading| github_anchor(&h.title) == github_anchor(&title);
            let anchor = match self.headings.iter().filter(same).count() {
                0 => github_anchor(&title),
                n => format!("{}-{n}", github_anchor(&title)),
            };
            self.headings.push(Heading { line: first.line, level, title, anchor });
        }
        let in_table = first.text.trim_start().starts_with('|');
        let start = first.line;
        let source = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        let mut prose = String::new();
        let mut rest = source.as_str();
        while let Some(at) = rest.find('`') {
            let ticks = rest[at..].len() - rest[at..].trim_start_matches('`').len();
            let after = &rest[at + ticks..];
            let escaped = rest[..at].ends_with('\\');
            prose.push_str(&rest[..at]);
            match closing(after, ticks).filter(|_| !escaped) {
                Some(end) => {
                    let line = start + source[..source.len() - after.len()].matches('\n').count();
                    let code = after[..end].replace('\n', " ");
                    // 表の中では、| を \| と書く
                    let code = if in_table { code.replace("\\|", "|") } else { code };
                    self.inline_codes.push(Located { line, text: code.trim().into() });
                    prose.extend(after[..end].chars().map(|c| if c == '\n' { c } else { ' ' }));
                    rest = &after[end + ticks..];
                }
                None => rest = after,
            }
        }
        prose.push_str(rest);
        self.prose.extend(prose.split('\n').enumerate().map(|(i, t)| Located { line: start + i, text: t.into() }));
    }
}

/// 閉じるバッククォートの位置。同じ数だけ続いているものが相手になる。
fn closing(text: &str, ticks: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(found) = text[at..].find('`') {
        let start = at + found;
        let run = text[start..].len() - text[start..].trim_start_matches('`').len();
        if run == ticks {
            return Some(start);
        }
        at = start + run;
    }
    None
}

/// コードブロックの囲み。
struct Fence {
    mark: char,
    length: usize,
    indent: usize,
}

impl Fence {
    fn open(line: &str) -> Option<Fence> {
        let body = line.trim_start();
        let mark = body.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let length = body.chars().take_while(|c| *c == mark).count();
        let info = &body[length..];
        (length >= 3 && !(mark == '`' && info.contains('`'))).then_some(Fence { mark, length, indent: line.len() - body.len() })
    }

    fn is_closed_by(&self, line: &str) -> bool {
        let body = line.trim();
        body.len() >= self.length && body.chars().all(|c| c == self.mark)
    }

    fn unindent<'a>(&self, line: &'a str) -> &'a str {
        let spaces = line.len() - line.trim_start_matches(' ').len();
        &line[spaces.min(self.indent)..]
    }
}

/// 前の行の段落と続かない行（空行・見出し・表の行・箇条書き・引用）か。
fn starts_new_part(line: &str) -> bool {
    static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:$|\||>|#{1,6}\s|[-*+]\s|\d+[.)]\s)").expect("正規表現"));
    // 見出しの次の行も続かないが、見出しに閉じないバッククォートを書くことは無いので、分けない
    ITEM.is_match(line)
}

fn heading(line: &str) -> Option<(usize, String)> {
    static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ {0,3}(#{1,6})\s+(.*?)(?:\s+#+)?\s*$").expect("正規表現"));
    HEADING.captures(line).map(|c| (c[1].len(), c[2].to_string()))
}

/// GitHub が見出しから作るリンク先の名前：小文字にし、記号を除き、空白を `-` にする。
pub fn github_anchor(title: &str) -> String {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\([^)]*\)").expect("正規表現"));
    static REMOVED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\w\- ]").expect("正規表現"));
    let text = LINK.replace_all(title, "$1").to_lowercase();
    REMOVED.replace_all(&text, "").replace(' ', "-")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: usize, text: &str) -> Located {
        Located { line, text: text.into() }
    }

    #[test]
    fn code_is_separated_from_prose() {
        let doc = ProcedureDocument::parse("a.md", "a `b\nc` [x](y.md) `[z](w.md)`\n\n  ```sh\n  p \\\n    q\n  ```\n``d ` e`` `閉じない\n- f`\n");
        assert_eq!(doc.inline_codes, [at(1, "b c"), at(2, "[z](w.md)"), at(8, "d ` e")]);
        assert_eq!(doc.links(), [at(2, "y.md")]);
        assert_eq!(doc.code_lines()[2], at(5, "p   q"));
    }

    #[test]
    fn anchors_follow_github() {
        let doc = ProcedureDocument::parse("a.md", "# 一人で通す（任意）\n## `sdh check` の A/B\n## A\n## A\n```\n# x\n```\n");
        let anchors: Vec<&str> = doc.headings.iter().map(|h| h.anchor.as_str()).collect();
        assert_eq!(anchors, ["一人で通す任意", "sdh-check-の-ab", "a", "a-1"]);
    }

    #[test]
    fn tables_belong_to_their_section() {
        let doc = ProcedureDocument::parse("a.md", "## s\n| a | b |\n|---|---|\n### t\n| `c \\| d` | e |\n## u\n| f |\n");
        assert_eq!(doc.table_rows("s").len(), 3);
        assert_eq!(doc.table_rows("u"), [["f"]]);
        assert!(doc.table_rows("無い節").is_empty());
        assert_eq!(doc.inline_codes, [at(5, "c | d")]);
    }

    #[test]
    fn body_starts_after_the_header() {
        let doc = ProcedureDocument::parse("a.md", "---\nname: x\n---\n本文\n");
        assert_eq!((doc.body_line(), doc.header().unwrap().get("name").unwrap().value.as_str()), (4, "x"));
        assert!(ProcedureDocument::parse("a.md", "本文\n").header().is_err());
    }
}

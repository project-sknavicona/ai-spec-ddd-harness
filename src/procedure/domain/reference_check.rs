//! 文書が指しているコマンド・ファイル・名前を、実際にあるものの一覧と照合する
//! （INV-0901-REAL-COMMAND・INV-0902-REAL-FILE）。

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

use super::command_line::{Invocation, invocations};
use super::command_list::CommandList;
use super::document::{Located, ProcedureDocument};
use super::plugin_contents::PluginContents;
use crate::foundation::domain::path;

/// 指摘 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub file: String,
    pub line: usize,
    pub problem: Problem,
}

/// 指摘の内容。文書に書いてある名前をそのまま持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    UnknownCommand { name: String },
    UnknownOption { command: String, option: String },
    MissingFile { target: String },
    MissingHeading { target: String },
    UnknownName { name: String },
    /// 人が `/` で呼び出せない skill かエージェントを、`/sdh:<名前>` と書いている。
    NotUserInvocable { name: String },
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}:{}: ", self.file, self.line)?;
        match &self.problem {
            Problem::UnknownCommand { name } => write!(f, "sdh {name} というコマンドはありません"),
            Problem::UnknownOption { command, option } => write!(f, "sdh {command} に --{option} というオプションはありません"),
            Problem::MissingFile { target } => write!(f, "{target} がありません"),
            Problem::MissingHeading { target } => write!(f, "{target} の見出しがありません"),
            Problem::UnknownName { name } => write!(f, "sdh:{name} という skill もエージェントもありません"),
            Problem::NotUserInvocable { name } => write!(f, "sdh:{name} は、人が / で呼び出せません"),
        }
    }
}

fn finding(doc: &ProcedureDocument, line: usize, problem: Problem) -> Finding {
    Finding { file: doc.path.clone(), line, problem }
}

/// 文書に書いてある sdh の呼び出しと、その行。
pub fn invocations_in(doc: &ProcedureDocument) -> Vec<(usize, Invocation)> {
    doc.code_lines().iter().flat_map(|l| invocations(&l.text).into_iter().map(|i| (l.line, i))).collect()
}

/// 一覧に無いコマンドとサブコマンド。
pub fn unknown_commands(doc: &ProcedureDocument, list: &CommandList) -> Vec<Finding> {
    let mut out = vec![];
    for (line, i) in invocations_in(doc) {
        let mut add = |name: String| out.push(finding(doc, line, Problem::UnknownCommand { name }));
        if !list.has_command(&i.command) {
            add(i.command);
            continue;
        }
        for sub in i.subcommands.iter().filter(|s| list.lacks_subcommand(&i.command, s)) {
            add(format!("{} {sub}", i.command));
        }
    }
    out
}

/// そのコマンドの一覧に無いオプション。コマンドが一覧に無いものは、[`unknown_commands`] だけが返す。
/// `-h` と `--help` はどのコマンドでも使い方を出すので、調べない。
pub fn unknown_options(doc: &ProcedureDocument, list: &CommandList) -> Vec<Finding> {
    let mut out = vec![];
    for (line, i) in invocations_in(doc) {
        if !list.has_command(&i.command) || i.subcommands.iter().any(|s| list.lacks_subcommand(&i.command, s)) {
            continue;
        }
        let accepted = |option: &str| match i.subcommands.as_slice() {
            [] => list.accepts(&i.command, None, option),
            subs => subs.iter().any(|s| list.accepts(&i.command, Some(s), option)),
        };
        for option in i.options.iter().filter(|o| !matches!(o.as_str(), "h" | "help") && !accepted(o)) {
            out.push(finding(doc, line, Problem::UnknownOption { command: i.name(), option: option.clone() }));
        }
    }
    out
}

/// インラインコードで書いたとき、プラグインのファイルとして調べるパスの先頭。
/// src/・spec/・demo/・.sdh/・.github/ は案件の例にも使うので、調べない。
const PLUGIN_FOLDERS: [&str; 8] = ["docs/", "skills/", "agents/", "hooks/", "templates/", "bin/", "scripts/", ".claude-plugin/"];

/// 指す先のファイルか見出しが無いもの。
pub fn missing_files(doc: &ProcedureDocument, contents: &PluginContents) -> Vec<Finding> {
    let mut out = vec![];
    for link in doc.links().iter().filter(|l| !is_outside(&l.text)) {
        let (file, anchor) = split_anchor(&link.text);
        let path = if file.is_empty() { doc.path.clone() } else { path::clean(&format!("{}/{file}", path::dir(&doc.path))) };
        out.extend(missing(doc, link, &path, anchor, contents));
    }
    for code in doc.inline_codes.iter().chain(&doc.plain_doc_paths()) {
        for word in code.text.split_whitespace().filter(|w| PLUGIN_FOLDERS.iter().any(|f| w.starts_with(f)) && !is_pattern(w)) {
            let (file, anchor) = split_anchor(word.trim_end_matches(['、', '。', ',', ';']));
            // docs/04 のような番号だけの書き方は、その番号の文書があればよい
            if !(is_number_only(file) && contents.has_prefix(&format!("{file}-"))) {
                out.extend(missing(doc, &Located { line: code.line, text: word.into() }, file, anchor, contents));
            }
        }
    }
    out.sort_by_key(|f| f.line);
    out
}

fn missing(doc: &ProcedureDocument, written: &Located, path: &str, anchor: Option<&str>, contents: &PluginContents) -> Option<Finding> {
    let target = written.text.clone();
    if !contents.has_path(path) {
        return Some(finding(doc, written.line, Problem::MissingFile { target }));
    }
    let lacks = anchor.is_some_and(|a| path.ends_with(".md") && !contents.has_anchor(path, a));
    lacks.then(|| finding(doc, written.line, Problem::MissingHeading { target }))
}

/// Web のリンク（`https:`・`mailto:` など）か、サーバーのルートからのパス。
fn is_outside(link: &str) -> bool {
    static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:[A-Za-z][A-Za-z0-9+.-]*:|/)").expect("正規表現"));
    SCHEME.is_match(link)
}

/// `skills/<名前>/SKILL.md` のように、1 つのファイルに決まらない書き方か。
fn is_pattern(word: &str) -> bool {
    word.contains(['<', '*', '{', '$', '…'])
}

fn is_number_only(path: &str) -> bool {
    path.strip_prefix("docs/").is_some_and(|n| n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// パスと、`#` の右の見出し。
fn split_anchor(target: &str) -> (&str, Option<&str>) {
    match target.split_once('#') {
        Some((file, anchor)) => (file, Some(anchor)),
        None => (target, None),
    }
}

/// `sdh:<名前>` か `/sdh:<名前>` と書いてあるもの 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalledName {
    pub line: usize,
    pub name: String,
    /// `/` を付けて、人が呼び出す形で書いてあるか。
    pub by_user: bool,
}

/// 文書のどこか（文・コード・先頭の YAML）に書いてある skill とエージェントの呼び出し。
pub fn called_names(doc: &ProcedureDocument) -> Vec<CalledName> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[^A-Za-z0-9_.:/-])(/?)sdh:([a-z][a-z0-9-]*)").expect("正規表現"));
    let mut out = vec![];
    for (i, line) in doc.text.lines().enumerate() {
        out.extend(NAME.captures_iter(line).map(|c| CalledName { line: i + 1, name: c[2].into(), by_user: !c[1].is_empty() }));
    }
    out
}

/// skill にもエージェントにも無い名前と、人が呼び出せないのに `/` を付けて書いた名前。
pub fn wrong_names(doc: &ProcedureDocument, contents: &PluginContents) -> Vec<Finding> {
    let mut out = vec![];
    for c in called_names(doc) {
        if !contents.has_name(&c.name) {
            out.push(finding(doc, c.line, Problem::UnknownName { name: c.name }));
        } else if c.by_user && !contents.is_user_invocable(&c.name) {
            out.push(finding(doc, c.line, Problem::NotUserInvocable { name: c.name }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_paths_in_code() {
        let contents = PluginContents::new(["docs/04-tool.md".to_string(), "skills/a/SKILL.md".to_string()], &[]);
        let targets = |text: &str| -> Vec<String> {
            missing_files(&ProcedureDocument::parse("README.md", text), &contents).into_iter().map(|f| f.to_string()).collect()
        };
        assert!(targets("`docs/04` `docs/` `skills/a` `skills/<名前>/SKILL.md` `cp docs/04-tool.md spec/x`").is_empty());
        assert_eq!(targets("`docs/05` `ls skills/b`"), ["README.md:1: docs/05 がありません", "README.md:1: skills/b がありません"]);
        assert_eq!(targets("[a](../x.md) [b](docs/)"), ["README.md:1: ../x.md がありません"]);
    }

    #[test]
    fn names_next_to_japanese() {
        let doc = ProcedureDocument::parse("a.md", "次は`/sdh:sdh-run`。続けてsdh:sdh-model、sdh::x、a/sdh:b、sdh:<名前>\n");
        let names: Vec<(String, bool)> = called_names(&doc).into_iter().map(|c| (c.name, c.by_user)).collect();
        assert_eq!(names, [("sdh-run".into(), true), ("sdh-model".into(), false)]);
    }
}

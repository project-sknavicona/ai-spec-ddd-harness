//! 文書が載せている一覧（コマンド・skill・エージェント・フォルダーの構成）を取り出す。

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use super::document::{CodeBlock, Located, ProcedureDocument};
use super::reference_check::{called_names, invocations_in};

/// 文書にコードの書式で書いてある sdh のコマンドの名前。
pub fn command_names(doc: &ProcedureDocument) -> BTreeSet<String> {
    invocations_in(doc).into_iter().map(|(_, i)| i.command).collect()
}

/// 節 section の表の 1 列目にある、skill かエージェントの名前（`-` でつないだ英字の語）。
pub fn table_names(doc: &ProcedureDocument, section: &str) -> BTreeSet<String> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[a-z]+(?:-[a-z]+)+").expect("正規表現"));
    let rows = doc.table_rows(section);
    let first_cells = rows.iter().filter_map(|r| r.first());
    first_cells.flat_map(|c| NAME.find_iter(c)).map(|m| m.as_str().to_string()).collect()
}

/// 節 section の表に `/sdh:<名前>` と書いてある、人が呼び出す skill の名前。
pub fn table_user_skills(doc: &ProcedureDocument, section: &str) -> BTreeSet<String> {
    let table: Vec<String> = doc.table_rows(section).iter().map(|r| r.join(" ")).collect();
    let table = ProcedureDocument::parse(&doc.path, &table.join("\n"));
    called_names(&table).into_iter().filter(|c| c.by_user).map(|c| c.name).collect()
}

/// フォルダーの構成を示すコードブロックの、行ごとのパス（プラグインのルートから）。
pub fn source_tree(doc: &ProcedureDocument) -> Vec<Located> {
    doc.blocks.iter().filter_map(tree_paths).flatten().collect()
}

/// `フォルダー/` の行と、その下に字下げした行があれば、構成を示すブロックとみなす。
fn tree_paths(block: &CodeBlock) -> Option<Vec<Located>> {
    let mut out = vec![];
    // 今いるフォルダーの、字下げの幅とパス
    let mut folders: Vec<(usize, String)> = vec![];
    let mut nested = false;
    for l in block.lines.iter().filter(|l| !l.text.trim().is_empty()) {
        let body = l.text.trim_start_matches([' ', '│', '├', '└', '─']);
        let indent = l.text.chars().count() - body.chars().count();
        let name = body.split_whitespace().next()?;
        folders.retain(|(width, _)| *width < indent);
        nested |= !folders.is_empty();
        let path = format!("{}{name}", folders.last().map_or("", |(_, p)| p.as_str()));
        if name.ends_with('/') {
            folders.push((indent, path.clone()));
        }
        out.push(Located { line: l.line, text: path });
    }
    nested.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trees_are_told_from_other_blocks() {
        let doc = ProcedureDocument::parse("a.md", "```\nREADME.md  説明\nsrc/\n  a/   説明\n    b.rs\n  c.rs\ndocs/\n```\n```sh\nls src/\n  x\n```\n```\nbin/\n├── sdh\n```\n");
        let paths: Vec<String> = source_tree(&doc).into_iter().map(|l| l.text).collect();
        assert_eq!(paths, ["README.md", "src/", "src/a/", "src/a/b.rs", "src/c.rs", "docs/", "bin/", "bin/sdh"]);
    }

    #[test]
    fn names_come_from_the_first_column() {
        let doc = ProcedureDocument::parse("a.md", "## s\n| a | b |\n|---|---|\n| `/sdh:sdh-run` | sdh-x |\n| p-a（2 体）・p-b | c |\n");
        assert_eq!(table_names(&doc, "s"), ["p-a", "p-b", "sdh-run"].map(String::from).into());
        assert_eq!(table_user_skills(&doc, "s"), ["sdh-run".to_string()].into());
    }
}

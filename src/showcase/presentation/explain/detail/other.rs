//! 変更要求と、形を決めていないファイルの全文。

use crate::foundation::domain::yaml_node::{Kind, Node};
use crate::showcase::domain::materials::SourceText;
use crate::showcase::presentation::explain::escape::{codes, esc};
use crate::showcase::presentation::explain::labels::cause_label;
use crate::showcase::presentation::explain::writer::PageWriter;
use crate::showcase::presentation::explain::yaml_notes::NotedFile;
use crate::specification::domain::change::Change;

/// 変更要求 1 つ。
pub fn change(page: &mut PageWriter, c: &Change) {
    page.h2(&format!("chg-{}", c.id), &format!("変更要求 {}：{}", c.id, c.title));
    let kind = match c.kind.as_str() {
        "add" => "add（追加）",
        "modify" => "modify（変更）",
        "shrink" => "shrink（縮小）",
        "remove" => "remove（削除）",
        written => written,
    };
    page.push(&format!(
        "<table class=\"kv\"><tr><th>種類</th><td>{}</td></tr><tr><th>原因の種類</th><td>{}</td></tr><tr><th>出典</th><td>{}</td></tr><tr><th>影響する要素</th><td>{}</td></tr><tr><th>理由</th><td>{}</td></tr></table>",
        esc(kind),
        page.values.or_dash(&cause_label(&c.cause)),
        codes(&c.sources),
        codes(&c.affects),
        page.values.or_dash(&c.rationale)
    ));
}

/// 形を決めていないファイル。YAML なら木の形で、ほかは原文のまま出す。
pub fn other_file(page: &mut PageWriter, source: &SourceText, file: &NotedFile) {
    page.h2(&format!("file-{}", source.path), &source.path);
    match &file.tree {
        Some(node) => page.push(&tree(file, node)),
        None => page.push(&format!("<pre>{}</pre>", esc(&source.text))),
    }
}

/// YAML の木。コメントも出す。
fn tree(file: &NotedFile, node: &Node) -> String {
    match node.kind {
        Kind::Map => {
            let mut rows = String::new();
            for (key, value) in node.pairs() {
                for comment in file.notes_at(key.line) {
                    rows.push_str(&format!("<div class=\"cm\"># {}</div>", esc(&comment)));
                }
                let is_nested = matches!(value.kind, Kind::Map | Kind::Seq) && !value.content.is_empty();
                let inside = if is_nested { tree(file, value) } else { format!(" {}", esc(&value.value)) };
                rows.push_str(&format!("<div><span class=\"k\">{}</span>{inside}</div>", esc(&key.value)));
            }
            format!("<div class=\"tree\">{rows}</div>")
        }
        Kind::Seq if node.content.iter().all(|item| item.kind == Kind::Scalar) => {
            let values: Vec<&str> = node.content.iter().map(|item| item.value.as_str()).collect();
            format!(" {}", esc(&values.join(", ")))
        }
        Kind::Seq => format!("<ol class=\"tl\">{}</ol>", node.content.iter().map(|item| format!("<li>{}</li>", tree(file, item))).collect::<String>()),
        _ => format!(" {}", esc(&node.value)),
    }
}

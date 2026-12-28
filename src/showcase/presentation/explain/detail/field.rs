//! 検査範囲の全文。

use super::contracts::ContractSide;
use super::environment;
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::escape::{code, codes, esc, num};
use crate::showcase::presentation::explain::figure::scope::{distinct, scope_svg};
use crate::showcase::presentation::explain::labels::{pattern_meaning, reader_by};
use crate::showcase::presentation::explain::writer::PageWriter;
use crate::showcase::presentation::explain::yaml_notes::{NotedFile, inline_notes, notes_html};
use crate::specification::domain::field::{Field, FieldCode, Reader};
use crate::specification::domain::flow::FlowSearch;

/// 検査範囲のファイル。
pub fn field(page: &mut PageWriter, given: &Materials, file: &NotedFile) {
    let Some(d) = &given.spec.field else { return };
    let f = &d.value;
    let read = f.code.clone().unwrap_or_default();

    page.h2("field-scope", "検査するフォルダー");
    page.push("<p class=\"lead2\">緑の枠の中のフォルダーにあるコードを、sdh コマンドが検査します。枠の中の箱は、コンテキストです。点線の箱は、枠に含めているのに、どのコンテキストにも割り当てていないフォルダーです。中のコードは検査できず、「未観測」として報告に出ます。</p>");
    page.push(&notes_html(&file.key_notes(&["code", "include"])));
    page.push(&notes_html(&file.key_notes(&["code", "exclude"])));
    page.push(&format!("<div class=\"card\">{}</div>", scope_svg(f, &read)));

    places(page, given, file, f, &read);

    page.h2("sec-field-readers", "言語ごとのコードの読み方");
    page.push(&notes_html(&file.key_notes(&["code", "readers"])));
    if read.readers.is_empty() {
        page.push("<p class=\"dim\">書かれていません。</p>");
    } else {
        readers(page, file, &read.readers);
    }
    if !read.names.is_empty() {
        page.h3("field-names", "名前を照合する規則");
        page.table_head(&["言語", "集約", "値オブジェクト", "プログラム名のパターン"]);
        for (i, rule) in read.names.iter().enumerate() {
            let cells = [esc(&rule.lang), page.values.or_dash(&rule.aggregate), page.values.or_dash(&rule.value_object), page.values.or_dash(&rule.program)];
            page.tr(&format!("field-name-{}", i + 1), "名前の規則", &cells);
        }
        page.table_end();
    }

    page.h2("field-laws", "使う法則と、検査する流れ");
    page.push(&notes_html(&file.key_notes(&["laws"])));
    page.push(&notes_html(&file.key_notes(&["flows"])));
    page.push(&format!(
        "<table class=\"kv\"><tr><th>法則（laws）</th><td>{}</td></tr><tr><th>流れ（flows）</th><td>{}</td></tr></table>",
        with_meanings(&f.laws),
        with_meanings(&f.flows)
    ));
    if let Some(search) = &f.search {
        page.push(&search_range(search));
    }

    ContractSide::Used.section(page, given);
    environment::section(page, given);
    out_of_field(page, file, f);
}

/// コンテキストと層ごとの、コードの保存場所。
fn places(page: &mut PageWriter, given: &Materials, file: &NotedFile, f: &Field, read: &FieldCode) {
    let maps = &read.contexts;
    let contexts = distinct(f.contexts.iter().map(String::as_str).chain(maps.iter().map(|m| m.context.as_str())));
    let layers = distinct(maps.iter().map(|m| m.layer.as_str()));
    let map = given.spec.context_map.as_ref();
    let title = |name: &str| map.and_then(|d| d.value.contexts.iter().rfind(|c| c.name == name)).map_or("", |c| c.title.as_str());
    page.h2("sec-field-contexts", "コンテキストと、コードの保存場所");
    page.push("<p class=\"lead2\">行がコンテキスト、列が層（コードを役割ごとに分けたもの）です。セルに書いたフォルダーのパターン（例 src/identity/domain/**）に一致するファイルを、その行のコンテキストの、その列の層のコードとして検査します。</p>");
    page.push(&notes_html(&file.key_notes(&["contexts"])));
    page.push(&notes_html(&file.key_notes(&["code", "contexts"])));
    page.table_head(&[&["コンテキスト"], layers.as_slice()].concat());
    for context in contexts {
        let unlisted = if f.contexts.iter().any(|c| c == context) { "" } else { "<div class=\"inote\">検査するコンテキスト（contexts）に無い</div>" };
        let mut cells = vec![format!("<b>{}</b><div class=\"dim\">{}</div>{unlisted}", esc(context), esc(title(context)))];
        for layer in &layers {
            let mut cell = String::new();
            for (i, m) in maps.iter().enumerate().filter(|(_, m)| m.context == context && m.layer == *layer) {
                let id = page.id(&format!("field-map-{}", i + 1), &format!("{context} の {layer} の保存場所 {}", m.r#match));
                cell.push_str(&format!("<div{id}>{}{}</div>", code(&m.r#match), inline_notes(&file.item_notes(&["code", "contexts"], i))));
            }
            cells.push(if cell.is_empty() { "<span class=\"dim\">―</span>".into() } else { cell });
        }
        page.tr(&format!("field-row-{context}"), &format!("コンテキスト {context}"), &cells);
    }
    page.table_end();
}

/// 言語ごとの読み方。どの言語も書いていない列は出さない。
fn readers(page: &mut PageWriter, file: &NotedFile, readers: &[Reader]) {
    let options = |r: &Reader| {
        let mut options = vec![];
        if !r.tsconfig.is_empty() {
            options.push(format!("tsconfig：{}", code(&r.tsconfig)));
        }
        if !r.format.is_empty() {
            options.push(format!("format：{}", esc(&r.format)));
        }
        if !r.copybook_paths.is_empty() {
            options.push(format!("copybook_paths：{}", codes(&r.copybook_paths)));
        }
        options.join("<br>")
    };
    let has_extensions = readers.iter().any(|r| !r.extensions.is_empty());
    let has_options = readers.iter().any(|r| !options(r).is_empty());
    let mut columns = vec!["言語", "読み方"];
    if has_extensions {
        columns.push("対象のファイル（拡張子・名前）");
    }
    columns.push("文字コード");
    if has_options {
        columns.push("そのほか");
    }
    page.table_head(&columns);
    for (i, r) in readers.iter().enumerate() {
        let mut cells = vec![format!("{}{}", esc(&r.lang), inline_notes(&file.item_notes(&["code", "readers"], i))), esc(reader_by(&r.by))];
        if has_extensions {
            cells.push(codes(&r.extensions));
        }
        cells.push(if r.encoding.is_empty() { "utf-8（既定）".into() } else { esc(&r.encoding) });
        if has_options {
            let options = options(r);
            cells.push(if options.is_empty() { "―".into() } else { options });
        }
        page.tr(&format!("field-reader-{}", r.lang), &format!("読み方 {}", r.lang), &cells);
    }
    page.table_end();
}

fn with_meanings(patterns: &[String]) -> String {
    if patterns.is_empty() {
        return "―".into();
    }
    patterns.iter().map(|pattern| format!("{}<span class=\"dim\">　{}</span>", code(pattern), esc(&pattern_meaning(pattern)))).collect::<Vec<_>>().join("<br>")
}

fn out_of_field(page: &mut PageWriter, file: &NotedFile, f: &Field) {
    page.h2("field-out", &format!("sdh コマンドが検査しないもの（検査対象外。{} 件）", f.out_of_field.len()));
    page.push("<p class=\"lead2\">このシステムの動作に関わるが、sdh コマンドが検査できないものです。sdh コマンドの結果に問題が無くても、ここに書いたものは検査していません。理由の欄で、なぜ検査できないかと、代わりにどこで確認するかを見てください。</p>");
    page.push(&notes_html(&file.key_notes(&["out_of_field"])));
    if f.out_of_field.is_empty() {
        page.push("<p class=\"dim\">ありません。</p>");
        return;
    }
    page.table_head(&["№", "検査しないもの", "理由と、代わりに確認する方法"]);
    for (i, out) in f.out_of_field.iter().enumerate() {
        let n = i + 1;
        let item = format!("{}{}", page.values.text(&out.item), inline_notes(&file.item_notes(&["out_of_field"], i)));
        let cells = [n.to_string(), item, page.values.text(&out.reason)];
        page.tr(&format!("field-out-{n}"), &format!("検査しないもの {n}"), &cells);
    }
    page.table_end();
}

/// 反例を探す範囲の段落。
pub fn search_range(search: &FlowSearch) -> String {
    let mut written = vec![];
    if search.seed != 0 {
        written.push(format!("種 {}", search.seed));
    }
    if search.min_lines != 0 || search.max_lines != 0 {
        written.push(format!("明細 {}〜{} 件", search.min_lines, search.max_lines));
    }
    if search.min_value != 0.0 || search.max_value != 0.0 {
        written.push(format!("金額 {}〜{}", num(search.min_value), num(search.max_value)));
    }
    if search.trials != 0 {
        written.push(format!("{} 組", search.trials));
    }
    format!("<p>反例の探索の範囲：{}</p>", esc(&written.join("、")))
}

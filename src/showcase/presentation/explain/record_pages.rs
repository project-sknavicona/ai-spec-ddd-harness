//! ファイルの中身をそのまま見せるページ：設計判断の記録、AI の目視の結果、工程成果物の原文。

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use super::amount::grouped;
use super::escape::{code, esc};
use super::frame::{Here, navigation, solo_page};
use super::labels::{bundle_title, visual_what, with_no};
use crate::showcase::domain::materials::{Materials, SourceText, StageMaterial};

/// 設計判断（ADR）の記録のページ。記録が無い ID でも、無いことを書いたページを返す。
pub fn decision_page(given: &Materials, id: &str) -> String {
    const KIND: &str = "設計判断の記録";
    let body = match given.spec.decisions.iter().find(|d| d.value.id == id) {
        Some(d) => {
            let written = d.text();
            // 先頭の YAML は題名と案として出すので、本文から除く
            let front_matter = written.strip_prefix("---").and_then(|rest| rest.split_once("\n---"));
            let text = front_matter.map_or(&*written, |(_, rest)| rest.trim_start_matches('-'));
            let rejected: String = d.value.rejected.iter().map(|r| format!("<li>{}：{}</li>", esc(&r.option), esc(&r.reason))).collect();
            format!(
                "<h1>{}<span class=\"sub\">{KIND}</span></h1><p class=\"lead2\">{}（{}）</p>{}<pre class=\"adr\">{}</pre>",
                esc(&d.value.title),
                esc(&d.value.id),
                code(&d.path),
                if rejected.is_empty() { String::new() } else { format!("<h2>選ばなかった案</h2><ul>{rejected}</ul>") },
                esc(text.trim())
            )
        }
        None => format!(
            "<h1>{0}<span class=\"sub\">{KIND}</span></h1><p class=\"warnbox\">{0} は、spec/decisions/ にありません。理由の文が挙げているのに記録が無いので、書いた人に確認してください。</p>",
            esc(id)
        ),
    };
    solo_page(&format!("{id} {KIND}"), &format!("{}{body}", navigation(None, Here::Other(KIND))))
}

/// AI の目視の結果のページ。記録を、出典と一緒に並べる。
pub fn visual_page(given: &Materials) -> String {
    const TITLE: &str = "AI の目視の結果";
    let files: String = if given.visual_files.is_empty() { "<p>まだありません。</p>".into() } else { given.visual_files.iter().map(visual_file).collect() };
    let body = format!(
        "{}<h1>{TITLE}<span class=\"sub\">.sdh/visual/</span></h1><p class=\"lead2\">sdh コマンドが読めない言語のファイルを、AI が読んで記録したものです。1 行が 1 つの記録で、「出典」が元のファイルの場所です。全部を照らす必要はありません。気になる元のファイルを 1〜2 件選び、記録と元のファイルが合っているかを見ます。</p>{files}",
        navigation(None, Here::Other(TITLE))
    );
    solo_page(TITLE, &body)
}

fn visual_file(file: &SourceText) -> String {
    let records: Vec<&str> = file.text.lines().filter(|line| !line.trim().is_empty()).collect();
    let row = |line: &&str| {
        let target = written_value(line, "target");
        format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            code(&written_value(line, "subject")),
            esc(&visual_what(&written_value(line, "axis"), &written_value(line, "predicate"))),
            if target.is_empty() { "（相手なし）".to_string() } else { code(&target) },
            code(&written_value(line, "source"))
        )
    };
    let rows: String = records.iter().map(row).collect();
    let sources: BTreeSet<String> = records.iter().map(|line| written_value(line, "source").split(':').next().unwrap_or("").to_string()).filter(|path| !path.is_empty()).collect();
    let count = records.len();
    format!(
        "<h2>{}</h2><p>記録 {count} 件。元のファイル：{}</p><details><summary>記録の一覧（{count} 件）を開く</summary><div class=\"scroll\"><table><thead><tr><th>対象</th><th>何を</th><th>相手</th><th>出典</th></tr></thead><tbody>{rows}</tbody></table></div></details>",
        esc(file.path.rsplit('/').next().unwrap_or("")),
        sources.iter().map(|path| code(path)).collect::<Vec<_>>().join(" ")
    )
}

/// 記録の 1 行に書いてある文字列の値を、書いてあるとおりに返す。形の崩れた行でも読めるように、JSON としては読まない。
fn written_value(line: &str, key: &str) -> String {
    static VALUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""([a-z]+)"\s*:\s*"((?:[^"\\]|\\.)*)""#).expect("目視の記録の正規表現は正しい"));
    VALUE.captures_iter(line).find(|c| &c[1] == key).map(|c| c[2].to_string()).unwrap_or_default()
}

/// リンクで来たときに、そのファイルを開く。
const OPEN_FILE_JS: &str = "(function(){var d=document.getElementById(decodeURIComponent(location.hash.slice(1)));if(d&&d.tagName==='DETAILS'){d.open=true;d.scrollIntoView();}})();";

/// 工程成果物のファイルの原文のページ。
pub fn raw_page(stage: &StageMaterial) -> String {
    let name = bundle_title(&stage.name);
    let file = |file: &SourceText| {
        let chars = file.text.chars().filter(|c| !c.is_whitespace()).count();
        format!("<details id=\"file-{0}\"><summary>{0}（{1} 字）</summary><pre>{2}</pre></details>", esc(&file.path), grouped(chars), esc(&file.text))
    };
    let files: String = stage.files.iter().map(file).collect();
    let body = format!(
        "{}<h1>{}<span class=\"sub\">原文</span></h1><p class=\"lead2\">工程成果物のファイルの内容です（要判断事項の一覧・要約・詳細は、これを図と表に起こしたものです）。</p>{files}<script>{OPEN_FILE_JS}</script>",
        navigation(Some(&stage.name), Here::Raw),
        esc(&name)
    );
    solo_page(&format!("{}原文", with_no(&name)), &body)
}

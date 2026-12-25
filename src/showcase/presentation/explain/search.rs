//! 資料全体の検索：ページから索引を作り、検索の欄を出す。

use std::sync::LazyLock;

use regex::Regex;

use super::escape::json_str;

const SEARCH_CSS: &str = include_str!("search.css");
const SEARCH_JS: &str = include_str!("search.js");

/// 要素 1 件に入れる本文の長さの上限（字）。
const ELEMENT_CHARS: usize = 4_000;
/// ページ全体の 1 件に入れる本文の長さの上限（字）。id の無いページも検索できるようにするため、長くする。
const PAGE_CHARS: usize = 60_000;
/// 見出しに使う、要素の文の字数。
const LABEL_CHARS: usize = 60;
/// 本文がこの字数より短い要素は、索引に入れない。
const MIN_CHARS: usize = 2;

/// 索引の 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// ページの題名
    pub page: String,
    /// ページの URL
    pub url: String,
    /// 要素の id。ページ全体なら空
    pub id: String,
    pub label: String,
    pub text: String,
}

/// 1 つのページの索引。id のある要素ごとの件と、ページ全体の件。
pub fn entries(url: &str, html: &str) -> Vec<Entry> {
    static WITH_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<([a-zA-Z][a-zA-Z0-9]*)\b[^>]*?\sid="([^"]+)""#).expect("索引の正規表現は正しい"));
    let page = between(html, "<title>", "</title>").map(text_of).unwrap_or_default();
    let body = without_parts(match (html.find("<main"), html.rfind("</main>")) {
        (Some(start), Some(end)) if start < end => &html[start..end],
        _ => html,
    });
    let entry = |id: &str, label: String, text: &str, limit: usize| Entry { page: page.clone(), url: url.to_string(), id: id.to_string(), label, text: cut(text, limit) };
    let mut entries = vec![];
    for (start, [tag, id]) in WITH_ID.captures_iter(&body).map(|c| (c.get(0).map_or(0, |found| found.start()), c.extract().1)) {
        let Some(end) = element_end(&body, start, tag) else { continue };
        let text = text_of(&body[start..end]);
        if text.chars().count() >= MIN_CHARS {
            entries.push(entry(id, cut(&text, LABEL_CHARS), &text, ELEMENT_CHARS));
        }
    }
    let all = text_of(&body);
    if !all.is_empty() {
        entries.push(entry("", page.clone(), &all, PAGE_CHARS));
    }
    entries
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(open)?;
    rest.split_once(close).map(|(inside, _)| inside)
}

/// 案内・図・スクリプトなど、索引に入れない要素を除く。
fn without_parts(html: &str) -> String {
    let mut out = html.to_string();
    for tag in ["script", "style", "template", "svg", "nav", "footer"] {
        let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
        while let Some(start) = out.find(&open)
            && let Some(length) = out[start..].find(&close)
        {
            out.replace_range(start..start + length + close.len(), " ");
        }
    }
    out
}

/// タグを除いた文。空白は 1 つにまとめる。
fn text_of(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                text.push(' ');
            }
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            c => text.push(c),
        }
    }
    let text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&nbsp;", " ").replace("&amp;", "&");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cut(text: &str, limit: usize) -> String {
    match text.char_indices().nth(limit) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

/// start の開きタグに対応する、閉じタグの終わり。閉じタグが無ければ None。
fn element_end(html: &str, start: usize, tag: &str) -> Option<usize> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut depth = 0usize;
    let mut at = start;
    loop {
        let rest = &html[at..];
        let next_close = rest.find(&close)?;
        match rest.find(&open) {
            Some(next_open) if next_open < next_close => {
                at += next_open + open.len();
                // 名前の始まりが同じだけの、別の要素（<tr に対する <track など）は数えない
                if html[at..].chars().next().is_none_or(|c| c == '>' || c == '/' || c.is_whitespace()) {
                    depth += 1;
                }
            }
            _ => {
                at += next_close + close.len();
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(at);
                }
            }
        }
    }
}

/// 索引のスクリプト。
pub fn index_js(entries: &[Entry]) -> String {
    let row = |e: &Entry| format!("{{\"p\":{},\"u\":{},\"i\":{},\"l\":{},\"x\":{}}}", json_str(&e.page), json_str(&e.url), json_str(&e.id), json_str(&e.label), json_str(&e.text));
    format!("window.SDH_INDEX=[\n{}\n];\n", entries.iter().map(row).collect::<Vec<_>>().join(",\n"))
}

/// 検索の欄。ページの上の案内に置く。
pub fn search_box() -> String {
    format!(
        "<span class=\"gfind\"><input type=\"search\" class=\"gsearch\" placeholder=\"全体を検索（番号・用語）\" aria-label=\"資料全体を検索（/ で移る）\" autocomplete=\"off\" data-idx=\"/search.js\"><span class=\"gres\" role=\"listbox\" hidden></span></span><script>{SEARCH_JS}</script><style>{SEARCH_CSS}</style>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexes_elements_with_ids_and_the_page() {
        let html = "<title>題 &amp; 名</title><main><nav id=\"n\">案内</nav><table><tr id=\"a\"><td>一</td><td>&lt;二&gt;</td></tr></table><p id=\"b\">三</p><script>x</script></main>";
        let found = entries("/s/model", html);
        let shown: Vec<(&str, &str, &str)> = found.iter().map(|e| (e.id.as_str(), e.label.as_str(), e.text.as_str())).collect();
        assert_eq!(shown, [("a", "一 <二>", "一 <二>"), ("", "題 & 名", "一 <二> 三")]);
        assert_eq!(found[0].url, "/s/model");
    }
}

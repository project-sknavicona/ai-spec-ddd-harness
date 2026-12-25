//! 前回との見比べ：ページの要素ごとに、追加した・変えた・削除したを調べ、印と変える前の内容を付ける。

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::escape::esc;
use super::writer::{Place, Rendered};

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("見比べの正規表現は正しい")
}

/// 見比べて分かった、違いのある要素。並びは、ページの場所の順。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Differences {
    pub added: Vec<Place>,
    pub changed: Vec<Place>,
    pub removed: Vec<Place>,
}

impl Differences {
    /// 追加した・変えた・削除した数。
    pub fn counts(&self) -> (usize, usize, usize) {
        (self.added.len(), self.changed.len(), self.removed.len())
    }

    /// 印を付けたページに増える場所。
    fn places(&self) -> Vec<Place> {
        let mut places = vec![("diff".to_string(), "変更の概要".to_string())];
        if !self.removed.is_empty() {
            places.push(("diff-removed".into(), "削除したもの".into()));
        }
        places.extend(self.removed.iter().map(|(id, label)| (format!("del-{id}"), format!("削除した：{label}"))));
        places.extend(self.changed.iter().map(|(id, label)| (format!("old-{id}"), format!("変える前：{label}"))));
        places
    }
}

/// id のある要素。
struct Element<'a> {
    tag: &'a str,
    /// 要素の範囲。見出しなら、次の見出しまでの節
    range: Range<usize>,
    /// 開きタグの終わり
    open_end: usize,
    /// 見比べる内容
    content: String,
}

impl Element<'_> {
    fn is_heading(&self) -> bool {
        matches!(self.tag, "h2" | "h3")
    }
}

/// 見比べない場所。前の見比べで付けたものと、原文。
fn is_skipped(id: &str) -> bool {
    id == "raw" || ["old-", "del-", "diff"].iter().any(|start| id.starts_with(start))
}

/// ページの場所のうち、本文にある要素。同じ id が 2 つあれば、後のもの。
fn elements(page: &Rendered) -> BTreeMap<&str, Element<'_>> {
    static OPEN_TAG: LazyLock<Regex> = LazyLock::new(|| pattern(r#"<([a-z][a-z0-9]*)\b[^>]*?\sid="([^"]+)"[^>]*>"#));
    static SECTION_END: LazyLock<Regex> = LazyLock::new(|| pattern(r"<h[23][\s>]|<footer"));
    static MARK_LINK: LazyLock<Regex> = LazyLock::new(|| pattern(r#"<a class="mk"[^>]*>[^<]*</a>"#));
    let html = page.html.as_str();
    let known: BTreeSet<&str> = page.places.iter().map(|(id, _)| id.as_str()).collect();
    let mut found = BTreeMap::new();
    for (whole, [tag, id]) in OPEN_TAG.captures_iter(html).filter_map(|c| Some((c.get(0)?.range(), [c.get(1)?.as_str(), c.get(2)?.as_str()]))) {
        if is_skipped(id) || !known.contains(id) {
            continue;
        }
        let end = if matches!(tag, "h2" | "h3") {
            SECTION_END.find_at(html, whole.end).map_or(html.len(), |next| next.start())
        } else {
            element_end(html, tag, whole.start).unwrap_or(whole.end)
        };
        let content = MARK_LINK.replace_all(&html[whole.start..end], "").into_owned();
        found.insert(id, Element { tag, range: whole.start..end, open_end: whole.end, content });
    }
    found
}

/// start の開きタグに対応する、閉じタグの終わり。
fn element_end(html: &str, tag: &str, start: usize) -> Option<usize> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut depth = 0usize;
    let mut at = start;
    while let Some(next) = html[at..].find('<') {
        at += next;
        let rest = &html[at..];
        if rest.starts_with(&close) {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(at + close.len());
            }
        } else if rest.strip_prefix(&open).is_some_and(|after| after.starts_with([' ', '>'])) {
            depth += 1;
        }
        at += 1;
    }
    None
}

/// 2 つのページを見比べる。
pub fn compare(now: &Rendered, before: &Rendered) -> Differences {
    differences(now, &elements(now), before, &elements(before))
}

fn differences(now: &Rendered, now_elements: &BTreeMap<&str, Element>, before: &Rendered, old_elements: &BTreeMap<&str, Element>) -> Differences {
    let mut found = Differences::default();
    for place in &now.places {
        let Some(element) = now_elements.get(place.0.as_str()) else { continue };
        match old_elements.get(place.0.as_str()) {
            None => found.added.push(place.clone()),
            // 節の中の違いは、中の要素で数える
            Some(old) if old.content != element.content && !element.is_heading() => found.changed.push(place.clone()),
            Some(_) => {}
        }
    }
    let is_removed = |(id, _): &&Place| old_elements.contains_key(id.as_str()) && !now_elements.contains_key(id.as_str());
    found.removed = before.places.iter().filter(is_removed).cloned().collect();
    found
}

/// 今のページに、基点との違いの印と、変える前の内容と、変更の概要を付ける。label は基点の名前。
pub fn marked_page(now: Rendered, before: &Rendered, label: &str) -> Rendered {
    let (now_elements, old_elements) = (elements(&now), elements(before));
    let found = differences(&now, &now_elements, before, &old_elements);
    let mut edits: Vec<(Range<usize>, String)> = vec![];
    for (id, _) in &now.places {
        let Some(element) = now_elements.get(id.as_str()) else { continue };
        let old = old_elements.get(id.as_str());
        if old.is_some_and(|old| old.content == element.content) {
            continue;
        }
        if element.is_heading() {
            let badge = if old.is_some() { "<span class=\"dbadge\">変更あり</span>" } else { "<span class=\"dbadge add\">追加した</span>" };
            edits.push((element.open_end..element.open_end, badge.to_string()));
            continue;
        }
        let open = element.range.start..element.open_end;
        let marked = |mark: &str| with_attribute(&now.html[open.clone()], &format!("data-d=\"{mark}\""));
        let replaced = match old {
            Some(old) => copy_of(&before.html[old.range.clone()], "old-", "old") + &marked("chg"),
            None => marked("add"),
        };
        edits.push((open, replaced));
    }
    let summary = summary(&found, before, &old_elements, label);
    // 後ろから変えれば、前の位置はずれない
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut html = now.html.clone();
    for (range, replaced) in edits {
        html.replace_range(range, &replaced);
    }
    let at = html.find("<h2").unwrap_or(html.len());
    html.insert_str(at, &summary);
    let places = now.places.iter().cloned().chain(found.places()).collect();
    Rendered { html, places, changes: Some(found.counts()), chars: now.chars }
}

fn with_attribute(tag: &str, attribute: &str) -> String {
    match tag.find([' ', '>']) {
        Some(at) => format!("{} {attribute}{}", &tag[..at], &tag[at..]),
        None => tag.to_string(),
    }
}

/// 変える前の要素の写し。同じ id が 2 つにならないように、id の頭に prefix を付ける。
fn copy_of(element: &str, prefix: &str, mark: &str) -> String {
    static ID: LazyLock<Regex> = LazyLock::new(|| pattern(r#"\sid="([^"]+)""#));
    let renamed = ID.replace_all(element, |c: &Captures| format!(" id=\"{prefix}{}\"", &c[1]));
    let open_end = renamed.find('>').map_or(0, |at| at + 1);
    with_attribute(&renamed[..open_end], &format!("data-d=\"{mark}\"")) + &renamed[open_end..]
}

/// ページの先頭に置く、変更の概要と、削除したもの。
fn summary(found: &Differences, before: &Rendered, old_elements: &BTreeMap<&str, Element>, label: &str) -> String {
    let joined = |items: Vec<String>| if items.is_empty() { "なし".to_string() } else { items.join("、") };
    let links = |places: &[Place]| joined(places.iter().map(|(id, label)| format!("<a href=\"#{}\">{}</a>", esc(id), esc(label))).collect());
    let mut summary = format!(
        "<h2 id=\"diff\">変更の概要</h2><p class=\"lead2\">{}からの違いです。追加した要素は緑、変えた要素は黄のマーカーで、変える前の内容を取り消し線で直前に並べています。</p>\
<ul class=\"dsum\"><li>追加した：{}</li><li>変えた：{}</li><li>削除した：{}</li></ul>",
        base_label(label),
        links(&found.added),
        links(&found.changed),
        joined(found.removed.iter().map(|(_, label)| esc(label)).collect())
    );
    let mut removed = String::new();
    for (id, label) in &found.removed {
        let Some(element) = old_elements.get(id.as_str()) else { continue };
        let copy = copy_of(&before.html[element.range.clone()], "del-", "del");
        let copy = match element.tag {
            "tr" => format!("<div class=\"scroll\"><table><tbody>{copy}</tbody></table></div>"),
            "li" => format!("<ul>{copy}</ul>"),
            _ => copy,
        };
        // 写しの中に同じ id があれば、外枠には付けない
        let own = format!("id=\"del-{}\"", esc(id));
        let attribute = if copy.contains(&own) || removed.contains(&own) { String::new() } else { format!(" {own}") };
        removed.push_str(&format!("<div class=\"dgone\"{attribute}><div class=\"dgl\">削除した：{}</div>{copy}</div>", esc(label)));
    }
    if !removed.is_empty() {
        summary.push_str(&format!("<h3 id=\"diff-removed\">削除したもの</h3>{removed}"));
    }
    summary
}

/// 基点の名前。コミットなら ID を、前回の記録なら文をそのまま出す。
pub fn base_label(label: &str) -> String {
    let is_commit = label.is_ascii() && !label.contains(char::is_whitespace);
    if is_commit { format!("基点 <code>{}</code> ", esc(label)) } else { esc(label) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(body: &str, ids: &[&str]) -> Rendered {
        let places = ids.iter().map(|id| (id.to_string(), format!("行 {id}"))).collect();
        Rendered { html: format!("<main><h2 id=\"sec\">節</h2>{body}<h2 id=\"raw\">原文</h2></main>"), places, changes: None, chars: 7 }
    }

    fn ids(places: &[Place]) -> Vec<&str> {
        places.iter().map(|(id, _)| id.as_str()).collect()
    }

    #[test]
    fn marks_added_changed_and_removed_rows() {
        let row = |id: &str, value: &str| format!("<tr id=\"{id}\"><td>{value}</td></tr>");
        let before = page(&[row("a", "1"), row("b", "2"), row("c", "3")].concat(), &["sec", "a", "b", "c", "raw"]);
        let now = page(&[row("a", "1"), row("b", "22"), row("d", "4")].concat(), &["sec", "a", "b", "d", "raw"]);
        let found = compare(&now, &before);
        assert_eq!((ids(&found.added), ids(&found.changed), ids(&found.removed)), (vec!["d"], vec!["b"], vec!["c"]));
        let marked = marked_page(now, &before, "HEAD~1");
        assert_eq!((marked.changes, marked.chars), (Some((1, 1, 1)), 7));
        assert_eq!(ids(&marked.places), ["sec", "a", "b", "d", "raw", "diff", "diff-removed", "del-c", "old-b"]);
        for part in [
            "基点 <code>HEAD~1</code> からの違いです",
            "<h2 id=\"sec\"><span class=\"dbadge\">変更あり</span>節</h2><tr id=\"a\"><td>1</td></tr>",
            "<tr data-d=\"old\" id=\"old-b\"><td>2</td></tr><tr data-d=\"chg\" id=\"b\"><td>22</td></tr>",
            "<tr data-d=\"add\" id=\"d\"><td>4</td></tr><h2 id=\"raw\">原文</h2>",
            "<tr data-d=\"del\" id=\"del-c\"><td>3</td></tr>",
        ] {
            assert!(marked.html.contains(part), "{part} が無い：{}", marked.html);
        }
    }

    #[test]
    fn nested_elements_are_compared_as_one() {
        let of = |inner: &str| page(&format!("<div id=\"a\"><div>{inner}</div><p>後</p></div>"), &["a"]);
        assert_eq!(compare(&of("x"), &of("x")), Differences::default());
        assert_eq!(ids(&compare(&of("x"), &of("y")).changed), ["a"]);
        let marked = marked_page(of("x"), &of("y"), "前回の承認（1 日）の記録");
        assert!(marked.html.contains("<div data-d=\"old\" id=\"old-a\"><div>y</div><p>後</p></div><div data-d=\"chg\" id=\"a\"><div>x</div>"));
        assert!(marked.html.contains("<p class=\"lead2\">前回の承認（1 日）の記録からの違いです"));
    }
}

//! 変わる前と後（変更の解説の台本の base）。
//!
//! 基点の仕様と今の仕様を、同じ仕組みで HTML に起こし、本文の要素（id の付いた表の行・項目・節）ごとに見比べる。
//! 形式ごとの知識は持たない（どの形式の本文にも同じように効く）。
//!   - 今だけにある要素：足した（印 data-d="add"）
//!   - 両方にあり中身が違う要素：変えた（印 data-d="chg"）。表の行などは、前の中身を取り消し線で直前に並べる（id は old-…）
//!   - 基点だけにある要素：消した。「変更の概要」の下にまとめて出す（id は del-…）
//!   - 節の見出しは、その節の中のどこかが変われば「変更あり」の印を付ける
//!
//! 原文（raw）は見比べない。

use std::collections::{BTreeMap, BTreeSet};

/// 本文の要素。
struct El {
    tag: String,
    /// 開きタグの始まりと、要素（節なら節）の終わり
    start: usize,
    end: usize,
    /// 開きタグの終わり（属性を足す場所の目安）
    open_end: usize,
    sig: String,
}

fn skip(id: &str) -> bool {
    id == "raw" || id.starts_with("old-") || id.starts_with("del-") || id.starts_with("diff")
}

/// HTML の中の、id の付いた要素を集める（ids に含まれるものだけ）。
fn elements(html: &str, ids: &BTreeSet<String>) -> BTreeMap<String, El> {
    let re = regex::Regex::new(r#"<([a-z][a-z0-9]*)\b[^>]*?\sid="([^"]+)"[^>]*>"#).expect("正規表現");
    let heads = regex::Regex::new(r"<h[23][\s>]|<footer").expect("正規表現");
    let mk = regex::Regex::new(r#"<a class="mk"[^>]*>[^<]*</a>"#).expect("正規表現");
    let mut out = BTreeMap::new();
    for c in re.captures_iter(html) {
        let id = c[2].to_string();
        if skip(&id) || !ids.contains(&id) {
            continue;
        }
        let m = c.get(0).expect("一致");
        let tag = c[1].to_string();
        let end = if tag == "h2" || tag == "h3" {
            // 節：次の見出しまで
            heads.find_at(html, m.end()).map(|x| x.start()).unwrap_or(html.len())
        } else {
            close_of(html, &tag, m.start()).unwrap_or(m.end())
        };
        let sig = mk.replace_all(&html[m.start()..end], "").into_owned();
        out.insert(id, El { tag, start: m.start(), end, open_end: m.end(), sig });
    }
    out
}

/// id の付いた要素の文字（タグを除く）。台本の検査で、セリフが言う数が、指す場所にあるかを確かめるために使う。
pub fn element_texts(html: &str, ids: &BTreeSet<String>) -> BTreeMap<String, String> {
    let re = regex::Regex::new(r#"<([a-z][a-z0-9]*)\b[^>]*?\sid="([^"]+)"[^>]*>"#).expect("正規表現");
    let heads = regex::Regex::new(r"<h[123][\s>]|<footer").expect("正規表現");
    let tags = regex::Regex::new(r"(?s)<(script|style|svg)\b.*?</(script|style|svg)>|<[^>]+>").expect("正規表現");
    let mut out = BTreeMap::new();
    for c in re.captures_iter(html) {
        let id = c[2].to_string();
        if !ids.contains(&id) {
            continue;
        }
        let m = c.get(0).expect("一致");
        let tag = &c[1];
        let end = if matches!(tag, "h1" | "h2" | "h3") { heads.find_at(html, m.end()).map(|x| x.start()).unwrap_or(html.len()) } else { close_of(html, tag, m.start()).unwrap_or(m.end()) };
        out.insert(id, super::html::unescape(&tags.replace_all(&html[m.start()..end], " ")));
    }
    out
}

/// start の開きタグに対応する閉じタグの終わり。
fn close_of(html: &str, tag: &str, start: usize) -> Option<usize> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut depth = 0usize;
    let mut i = start;
    while i < html.len() {
        let rest = &html[i..];
        if rest.starts_with(&close) {
            depth -= 1;
            if depth == 0 {
                return Some(i + close.len());
            }
            i += close.len();
        } else if rest.starts_with(&open) && rest[open.len()..].starts_with([' ', '>']) {
            depth += 1;
            i += open.len();
        } else {
            i += rest.chars().next().map(char::len_utf8).unwrap_or(1);
        }
    }
    None
}

/// 開きタグに属性を足す。
fn with_attr(open_tag: &str, attr: &str) -> String {
    match open_tag.find([' ', '>']) {
        Some(i) => format!("{} {attr}{}", &open_tag[..i], &open_tag[i..]),
        None => open_tag.to_string(),
    }
}

/// 前の中身の写し（id を old- / del- に変え、印を付ける）。
fn copy_of(html: &str, prefix: &str, mark: &str) -> String {
    let re = regex::Regex::new(r#"\sid="([^"]+)""#).expect("正規表現");
    let renamed = re.replace_all(html, |c: &regex::Captures| format!(" id=\"{prefix}{}\"", &c[1])).into_owned();
    let i = renamed.find('>').map(|x| x + 1).unwrap_or(0);
    format!("{}{}", with_attr(&renamed[..i], &format!("data-d=\"{mark}\"")), &renamed[i..])
}

/// 見比べた結果。
pub struct Diff {
    pub html: String,
    /// 足した・変えた・消した要素（id と見出し）
    pub added: Vec<(String, String)>,
    pub changed: Vec<(String, String)>,
    pub removed: Vec<(String, String)>,
}

/// now（今の本文）に、base（基点の本文）との違いの印を付ける。labels は id → 見出し。
pub fn mark(now: &str, base: &str, now_labels: &[(String, String)], base_labels: &[(String, String)], base_ref: &str) -> Diff {
    let now_ids: BTreeSet<String> = now_labels.iter().map(|(i, _)| i.clone()).collect();
    let base_ids: BTreeSet<String> = base_labels.iter().map(|(i, _)| i.clone()).collect();
    let a = elements(now, &now_ids);
    let b = elements(base, &base_ids);
    // 差し込み（位置 → 文字）。後ろから差し込むので、位置は元の HTML のまま使える
    let mut ins: Vec<(usize, String)> = vec![];
    let (mut added, mut changed, mut removed) = (vec![], vec![], vec![]);
    for (id, label) in now_labels {
        let Some(e) = a.get(id) else { continue };
        let heading = e.tag == "h2" || e.tag == "h3";
        match b.get(id) {
            None => {
                if heading {
                    ins.push((e.open_end, "<span class=\"dbadge add\">追加した</span>".into()));
                } else {
                    ins.push((e.start, format!("\u{0}{}", e.open_end)));
                }
                added.push((id.clone(), label.clone()));
            }
            Some(o) if o.sig != e.sig => {
                if heading {
                    ins.push((e.open_end, "<span class=\"dbadge\">変更あり</span>".into()));
                } else {
                    // 前の中身を直前に並べ、今の要素に印を付ける
                    ins.push((e.start, format!("{}\u{0}{}", copy_of(&base[o.start..o.end], "old-", "old"), e.open_end)));
                    changed.push((id.clone(), label.clone()));
                }
            }
            Some(_) => {}
        }
    }
    for (id, label) in base_labels {
        if a.contains_key(id) {
            continue;
        }
        if !b.contains_key(id) {
            continue;
        }
        removed.push((id.clone(), label.clone()));
    }
    // 差し込む（\0 は「この要素の開きタグに data-d を足す」の印。後ろの数字は開きタグの終わり）
    ins.sort_by_key(|(p, _)| std::cmp::Reverse(*p));
    let mut html = now.to_string();
    for (pos, s) in ins {
        if let Some((before, open_end)) = s.split_once('\u{0}') {
            let open_end: usize = open_end.parse().unwrap_or(pos);
            let mark = if before.is_empty() { "add" } else { "chg" };
            let tag = with_attr(&html[pos..open_end], &format!("data-d=\"{mark}\""));
            html.replace_range(pos..open_end, &format!("{before}{tag}"));
        } else {
            html.insert_str(pos, &s);
        }
    }
    // 変更の概要（本文の先頭）
    let link = |v: &[(String, String)]| -> String {
        if v.is_empty() {
            return "なし".into();
        }
        v.iter().map(|(id, l)| format!("<a href=\"#{}\">{}</a>", super::html::escape(id), super::html::escape(l))).collect::<Vec<_>>().join("、")
    };
    let mut gone = String::new();
    for (id, label) in &removed {
        let Some(o) = b.get(id) else { continue };
        let body = copy_of(&base[o.start..o.end], "del-", "del");
        let wrapped = match o.tag.as_str() {
            "tr" => format!("<div class=\"scroll\"><table><tbody>{body}</tbody></table></div>"),
            "li" => format!("<ul>{body}</ul>"),
            _ => body,
        };
        // 写しの中に同じ id があれば、外枠には付けない（同じ id が 2 つあると、リンクの行き先が定まらない）
        let own = format!("id=\"del-{}\"", super::html::escape(id));
        let attr = if wrapped.contains(&own) || gone.contains(&own) { String::new() } else { format!(" {own}") };
        gone.push_str(&format!("<div class=\"dgone\"{attr}><div class=\"dgl\">削除した：{}</div>{wrapped}</div>", super::html::escape(label)));
    }
    let summary = format!(
        "<h2 id=\"diff\">変更の概要</h2><p class=\"lead2\">{}からの違いです。追加した要素は緑、変えた要素は黄のマーカーで、変える前の内容を取り消し線で直前に並べています。</p>\
<ul class=\"dsum\"><li>追加した：{}</li><li>変えた：{}</li><li>削除した：{}</li></ul>{}",
        base_label(base_ref),
        link(&added),
        link(&changed),
        if removed.is_empty() { "なし".to_string() } else { removed.iter().map(|(_, l)| super::html::escape(l)).collect::<Vec<_>>().join("、") },
        if gone.is_empty() { String::new() } else { format!("<h3 id=\"diff-removed\">削除したもの</h3>{gone}") }
    );
    // 本文の最初の見出しの前に置く
    let at = html.find("<h2").unwrap_or(html.len());
    html.insert_str(at, &summary);
    Diff { html, added, changed, removed }
}

/// 基点の書き方。コミット（変更の解説の base）なら ID を、そうでなければ（前回の審査・承認の記録など）文をそのまま出す。
fn base_label(base_ref: &str) -> String {
    let is_ref = !base_ref.contains(char::is_whitespace) && base_ref.is_ascii();
    if is_ref { format!("基点 <code>{}</code> ", super::html::escape(base_ref)) } else { super::html::escape(base_ref) }
}

/// 見比べたときに増える、台本が指せる場所。
pub fn extra_targets(d: &Diff) -> Vec<(String, String)> {
    let mut v = vec![("diff".to_string(), "変更の概要".to_string())];
    if !d.removed.is_empty() {
        v.push(("diff-removed".into(), "削除したもの".into()));
    }
    for (id, l) in &d.removed {
        v.push((format!("del-{id}"), format!("削除した：{l}")));
    }
    for (id, l) in &d.changed {
        v.push((format!("old-{id}"), format!("変える前：{l}")));
    }
    v
}

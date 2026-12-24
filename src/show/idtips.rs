//! 資料の中の ID（REL-0001・FEAT-0009-DOOD・AC-0002-01 など）に、それが何かを短く説明するツールチップを付ける。
//! ページを作り終えた HTML の文（タグの外）にある ID を、data-tip 付きの要素で囲む（図の中では tspan、ほかは span）。
//! 説明は仕様から作る：関係は上流→下流と型と注記、機能・流れは題、要求は EARS の文、受入基準は操作と結果、など。

use std::collections::BTreeMap;

use crate::spec::Spec;

use super::html::escape as esc;

/// 説明の長さの上限（字）。
const MAX_TIP: usize = 150;

fn head(s: &str, n: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= n { s } else { s.chars().take(n).collect::<String>() + "…" }
}

/// ID → 説明。
pub fn tip_map(s: &Spec) -> BTreeMap<String, String> {
    let mut m: BTreeMap<String, String> = BTreeMap::new();
    let mut put = |id: &str, text: String| {
        let t = head(&text, MAX_TIP);
        m.entry(id.to_string()).or_insert_with(|| t.clone());
        let core = crate::spec::id_core(id);
        if core != id {
            m.entry(core.to_string()).or_insert(t);
        }
    };
    let ctx = |c: &str| super::ctx_label(s, c);
    if let Some(cm) = &s.context_map {
        for r in &cm.value.relations {
            let pat = super::html::pattern_text(&r.pattern);
            let note = super::html::notes_text(&super::html::relation_notes(s, &r.id));
            let what = if note.is_empty() { super::first_sentence(&r.rationale) } else { super::first_sentence(&note) };
            put(&r.id, format!("関係：{} → {}（{}）。{}", ctx(&r.upstream), ctx(&r.downstream), if pat.is_empty() { r.pattern.as_str() } else { pat }, what));
            for t in &r.translations {
                put(&t.id, format!("変換（{}）：値 {} の書き方を、{} から {} に移す", r.id, t.value, ctx(&r.upstream), ctx(&r.downstream)));
            }
        }
    }
    for d in &s.models {
        let mm = &d.value;
        for a in &mm.aggregates {
            for i in &a.invariants {
                put(&i.id, format!("不変条件（{}・{}）：{}", ctx(&mm.context), a.name, i.statement));
            }
        }
        for p in &mm.policies {
            put(&p.id, format!("方針（{}）{}：{}", ctx(&mm.context), p.name, p.statement));
        }
    }
    for d in &s.flows {
        let f = &d.value;
        put(&f.id, format!("流れ：{}", f.title));
        for e in &f.end_to_end {
            put(&e.id, format!("通しの約束（{}）：{}", f.id, e.statement));
        }
    }
    for d in &s.features {
        let f = &d.value;
        put(&f.id, format!("機能：{}", f.title));
        for r in &f.requirements {
            put(&r.id, format!("要求（{}）：{}", f.id, r.ears));
        }
        for a in &f.acceptance {
            put(&a.id, format!("受入基準（{}）：{} → {}", a.requirement, head(&a.when, 50), a.then));
        }
    }
    for d in &s.changes {
        put(&d.value.id, format!("変更要求：{}", d.value.title));
    }
    for d in &s.decisions {
        put(&d.value.id, format!("設計判断の記録：{}", d.value.title));
    }
    for d in &s.observations {
        put(&d.value.id, format!("観測記録：{}", d.value.title));
    }
    if let Some(l) = &s.laws {
        for x in &l.value.laws {
            put(&x.id, format!("この案件の法則：{}", x.title));
        }
    }
    m
}

/// HTML の文の中の ID に、説明のツールチップを付ける。
pub fn id_tips(s: &Spec, html: &str) -> String {
    let tips = tip_map(s);
    if tips.is_empty() {
        return html.to_string();
    }
    apply(&tips, html)
}

fn apply(tips: &BTreeMap<String, String>, html: &str) -> String {
    let re = regex::Regex::new(r"(?-u:\b)[A-Z][A-Z0-9]*-[0-9]+(?:-[0-9]+)*(?:-[A-Z][A-Z0-9]*)*(?-u:\b)").expect("正規表現");
    let mut out = String::with_capacity(html.len() + html.len() / 8);
    // 中を見ない要素（スクリプト・スタイル・題）と、図の中か
    let mut skip: Option<&'static str> = None;
    let mut svg = 0i32;
    let mut i = 0;
    let b = html.as_bytes();
    while i < html.len() {
        if b[i] == b'<' {
            let end = html[i..].find('>').map(|e| i + e + 1).unwrap_or(html.len());
            let tag = &html[i..end];
            let low = tag.to_ascii_lowercase();
            if let Some(sk) = skip {
                if low.starts_with(&format!("</{sk}")) {
                    skip = None;
                }
            } else {
                for t in ["script", "style", "title", "textarea"] {
                    if low.starts_with(&format!("<{t}")) && !low.ends_with("/>") {
                        skip = Some(t);
                    }
                }
                if low.starts_with("<svg") {
                    svg += 1;
                } else if low.starts_with("</svg") {
                    svg -= 1;
                }
            }
            out.push_str(tag);
            i = end;
            continue;
        }
        let end = html[i..].find('<').map(|e| i + e).unwrap_or(html.len());
        let text = &html[i..end];
        if skip.is_some() || !text.contains('-') {
            out.push_str(text);
        } else {
            let mut last = 0;
            for m in re.find_iter(text) {
                let id = m.as_str();
                let tip = tips.get(id).or_else(|| tips.get(crate::spec::id_core(id)));
                let Some(tip) = tip else { continue };
                out.push_str(&text[last..m.start()]);
                let el = if svg > 0 { "tspan" } else { "span" };
                out.push_str(&format!("<{el} class=\"idref\" data-tip=\"{}\">{id}</{el}>", esc(tip)));
                last = m.end();
            }
            out.push_str(&text[last..]);
        }
        i = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_in_text_get_a_tip_but_not_in_attributes_scripts_or_titles() {
        let mut t = BTreeMap::new();
        t.insert("REL-0001".to_string(), "関係：隔離環境 → エンジン".to_string());
        t.insert("AC-0002-01".to_string(), "受入基準 \"x\"".to_string());
        let h = "<title>REL-0001</title><p id=\"rel-REL-0001\">REL-0001 と AC-0002-01-KEY、REL-9999</p><script>var a='REL-0001';</script><svg><text>REL-0001（値）</text></svg>";
        let o = apply(&t, h);
        assert_eq!(
            o,
            "<title>REL-0001</title><p id=\"rel-REL-0001\"><span class=\"idref\" data-tip=\"関係：隔離環境 → エンジン\">REL-0001</span> と <span class=\"idref\" data-tip=\"受入基準 &quot;x&quot;\">AC-0002-01-KEY</span>、REL-9999</p><script>var a='REL-0001';</script><svg><text><tspan class=\"idref\" data-tip=\"関係：隔離環境 → エンジン\">REL-0001</tspan>（値）</text></svg>"
        );
    }
}

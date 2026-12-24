//! 資料全体の横断検索。ページの HTML から、id の付いた要素ごとに文を集めて索引（search.js）にし、
//! 全部のページの上の案内に置いた検索の欄から引く。索引は、検索の欄に初めて入ったときに読む（ページを開くたびには読まない）。
//! 書き出しでは file:// で開くので、索引は JSON ではなくスクリプト（window.SDH_INDEX）にする（file:// では fetch できないため）。

use super::explain::json_str;

/// 索引の 1 件。
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// ページの題（<title>）
    pub page: String,
    /// 行き先（サーバーの場所。書き出しでは、ファイルの場所に置き換える）
    pub url: String,
    /// 要素の id（ページ全体の件は空）
    pub id: String,
    /// 見出し（要素の文の頭）
    pub label: String,
    /// 本文
    pub text: String,
}

/// 1 件の本文の長さの上限（文字）。
const MAX_TEXT: usize = 4000;
/// ページ全体の件の本文の長さの上限（文字）。原文のページなど、id の無いページも引けるようにするため。
const MAX_PAGE_TEXT: usize = 60000;

/// 索引に入れない部分（案内・目次・図・台本・スクリプトなど）を取り除く。
fn strip_blocks(h: &str) -> String {
    let mut out = h.to_string();
    for (open, close) in [("<script", "</script>"), ("<style", "</style>"), ("<template", "</template>"), ("<svg", "</svg>"), ("<nav", "</nav>"), ("<footer", "</footer>")] {
        loop {
            let Some(a) = out.find(open) else { break };
            let Some(b) = out[a..].find(close) else { break };
            out.replace_range(a..a + b + close.len(), " ");
        }
    }
    out
}

/// タグを除いた文（空白はまとめる）。
fn text_of(h: &str) -> String {
    let mut o = String::with_capacity(h.len());
    let mut in_tag = false;
    for c in h.chars() {
        match c {
            '<' => {
                in_tag = true;
                o.push(' ');
            }
            '>' if in_tag => in_tag = false,
            _ if !in_tag => o.push(c),
            _ => {}
        }
    }
    let o = o.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&nbsp;", " ").replace("&amp;", "&");
    o.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n).collect::<String>() + "…" }
}

/// 開きタグ（pos から始まる）に対応する閉じタグの終わりの位置。同じ名前の入れ子を数える。
fn close_of(h: &str, pos: usize, tag: &str) -> Option<usize> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut depth = 0usize;
    let mut i = pos;
    while i < h.len() {
        let rest = &h[i..];
        let no = rest.find(&open);
        let nc = rest.find(&close)?;
        match no {
            // 同じ名前の開きタグ（<tr と <track のような前方一致は除く）
            Some(o) if o < nc => {
                let after = rest[o + open.len()..].chars().next().unwrap_or('>');
                if after == '>' || after.is_whitespace() || after == '/' {
                    depth += 1;
                }
                i += o + open.len();
            }
            _ => {
                depth = depth.saturating_sub(1);
                i += nc + close.len();
                if depth == 0 {
                    return Some(i);
                }
            }
        }
    }
    None
}

/// 1 つのページの索引。url はページのサーバーの場所。
pub fn entries(url: &str, html: &str) -> Vec<Entry> {
    let page = html.find("<title>").and_then(|a| html[a + 7..].find("</title>").map(|b| text_of(&html[a + 7..a + 7 + b]))).unwrap_or_default();
    let body = match (html.find("<main"), html.rfind("</main>")) {
        (Some(a), Some(b)) if a < b => &html[a..b],
        _ => html,
    };
    let body = strip_blocks(body);
    let mut out = vec![];
    let re = regex::Regex::new(r#"<([a-zA-Z][a-zA-Z0-9]*)\b[^>]*?\sid="([^"]+)""#).expect("正規表現");
    for c in re.captures_iter(&body) {
        let (m, tag, id) = (c.get(0).expect("全体"), &c[1], &c[2]);
        let Some(end) = close_of(&body, m.start(), tag) else { continue };
        let text = text_of(&body[m.start()..end]);
        if text.chars().count() < 2 {
            continue;
        }
        out.push(Entry { page: page.clone(), url: url.to_string(), id: id.to_string(), label: cut(&text, 60), text: cut(&text, MAX_TEXT) });
    }
    let all = text_of(&body);
    if !all.is_empty() {
        out.push(Entry { page: page.clone(), url: url.to_string(), id: String::new(), label: page.clone(), text: cut(&all, MAX_PAGE_TEXT) });
    }
    out
}

/// 索引のスクリプト（search.js）。url は、書き出しではファイルの場所（一番上からの相対）、サーバーでは先頭の / を除いた場所。
pub fn index_js(es: &[Entry]) -> String {
    let rows: Vec<String> = es
        .iter()
        .map(|e| format!("{{\"p\":{},\"u\":{},\"i\":{},\"l\":{},\"x\":{}}}", json_str(&e.page), json_str(&e.url), json_str(&e.id), json_str(&e.label), json_str(&e.text)))
        .collect();
    format!("window.SDH_INDEX=[\n{}\n];\n", rows.join(",\n"))
}

/// 検索の欄（案内の右上に置く）。data-idx は索引の場所（書き出しでは相対の場所に置き換える）。
pub(super) fn search_box() -> String {
    format!(
        "<span class=\"gfind\"><input type=\"search\" class=\"gsearch\" placeholder=\"全体を検索（番号・用語）\" aria-label=\"資料全体を検索（/ で移る）\" autocomplete=\"off\" data-idx=\"/search.js\"><span class=\"gres\" role=\"listbox\" hidden></span></span><script>{SEARCH_JS}</script><style>{SEARCH_CSS}</style>"
    )
}

const SEARCH_CSS: &str = r#"
.gfind{position:relative;display:inline-block}
.gsearch{font:inherit;font-size:13.5px;width:min(22em,60vw);border:1.5px solid var(--line);border-radius:999px;background:var(--bg);color:var(--fg);padding:2px 12px}
.gsearch:focus{outline:none;border-color:var(--acc);box-shadow:0 0 0 3px var(--accbg)}
.gres{position:absolute;right:0;top:calc(100% + 4px);z-index:60;width:min(640px,92vw);max-height:70vh;overflow:auto;background:var(--card);border:1px solid var(--line);border-radius:10px;box-shadow:0 8px 24px rgba(0,0,0,.18);padding:4px;font-size:13.5px;text-align:left}
.gres .gr{display:block;padding:6px 8px;border-radius:6px;text-decoration:none;color:var(--fg)}
.gres .gr:hover,.gres .gr.on{background:var(--accbg)}
.gres .grp{font-size:11.5px;color:var(--mut)}
.gres .grl{font-weight:700;display:block}
.gres .grx{display:block;font-size:12.5px;color:var(--mut);overflow-wrap:anywhere}
.gres mark{background:var(--hl);color:inherit;border-radius:2px;padding:0 1px}
.gres .grn{padding:4px 8px;font-size:12px;color:var(--mut)}
:target{scroll-margin-top:16px;animation:gtarget 2.4s ease}
@keyframes gtarget{0%,40%{background:var(--hl)}100%{background:transparent}}
"#;

/// 検索の動き。索引は初めて欄に入ったときに読む。語は空白で区切って、すべてを含む件を出す（大文字・小文字と全角・半角は区別しない）。
const SEARCH_JS: &str = r#"(()=>{const me=document.currentScript;const wrap=me&&me.previousElementSibling;if(!wrap)return;const inp=wrap.querySelector('.gsearch'),box=wrap.querySelector('.gres');if(!inp||!box)return;
const src=inp.dataset.idx;const root=src.replace(/search\.js$/,'');let loading=null,hits=[],sel=-1;
const norm=s=>(s||'').normalize('NFKC').toLowerCase();
const esc=s=>s.replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
function load(){if(window.SDH_INDEX)return Promise.resolve();if(loading)return loading;loading=new Promise((ok,ng)=>{const s=document.createElement('script');s.src=src;s.onload=ok;s.onerror=()=>{loading=null;ng();};document.head.appendChild(s);});return loading;}
function mark(s,ts){let o=esc(s);ts.forEach(t=>{if(!t)return;const re=new RegExp(t.replace(/[.*+?^${}()|[\]\\]/g,'\\$&'),'gi');o=o.replace(re,m=>'<mark>'+m+'</mark>');});return o;}
function snip(x,ts){const n=norm(x);let at=-1;for(const t of ts){const k=n.indexOf(t);if(k>=0&&(at<0||k<at))at=k;}if(at<0)at=0;const a=Math.max(0,at-40);return (a>0?'…':'')+x.slice(a,a+140)+(a+140<x.length?'…':'');}
function run(){const q=inp.value.trim();const ts=norm(q).split(/\s+/).filter(Boolean);sel=-1;if(!ts.length){box.hidden=true;box.innerHTML='';return;}
 if(!window.SDH_INDEX){box.hidden=false;box.innerHTML='<div class="grn">索引を読んでいます…</div>';load().then(run,()=>{box.innerHTML='<div class="grn">索引（search.js）を読めませんでした</div>';});return;}
 const res=[];const pageHit=new Set();
 for(const e of window.SDH_INDEX){if(!e.n)e.n=norm(e.l+' '+e.x);if(!ts.every(t=>e.n.includes(t)))continue;let sc=0;const l=norm(e.l),i=norm(e.i);ts.forEach(t=>{if(i===t||l.startsWith(t))sc+=30;else if(i.includes(t))sc+=12;if(l.includes(t))sc+=6;});sc+=e.i?4:0;sc-=Math.min(3,e.x.length/1500);if(e.i)pageHit.add(e.u);res.push([sc,e]);}
 hits=res.filter(([,e])=>e.i||!pageHit.has(e.u)).sort((a,b)=>b[0]-a[0]).map(r=>r[1]);
 const shown=hits.slice(0,40);
 box.innerHTML=(shown.length?'':'<div class="grn">見つかりませんでした</div>')+shown.map((e,k)=>'<a class="gr" role="option" data-k="'+k+'" href="'+esc(root+e.u+(e.i&&!e.u.includes('#')?'#'+encodeURIComponent(e.i):''))+'"><span class="grp">'+esc(e.p)+'</span><span class="grl">'+mark(e.l,ts)+'</span>'+(e.x!==e.l?'<span class="grx">'+mark(snip(e.x,ts),ts)+'</span>':'')+'</a>').join('')+(hits.length>shown.length?'<div class="grn">ほかに '+(hits.length-shown.length)+' 件。語を追加すると絞れます</div>':(shown.length?'<div class="grn">'+hits.length+' 件</div>':''));
 box.hidden=false;}
function move(d){const as=[...box.querySelectorAll('.gr')];if(!as.length)return;sel=(sel+d+as.length)%as.length;as.forEach((a,k)=>a.classList.toggle('on',k===sel));as[sel].scrollIntoView({block:'nearest'});}
let t=0;inp.addEventListener('input',()=>{clearTimeout(t);t=setTimeout(run,120);});
inp.addEventListener('focus',()=>{load().catch(()=>{});if(inp.value.trim())run();});
inp.addEventListener('keydown',e=>{if(e.key==='ArrowDown'){e.preventDefault();move(1);}else if(e.key==='ArrowUp'){e.preventDefault();move(-1);}else if(e.key==='Enter'){const as=box.querySelectorAll('.gr');const a=as[sel<0?0:sel];if(a){e.preventDefault();location.href=a.href;}}else if(e.key==='Escape'){box.hidden=true;inp.blur();}});
document.addEventListener('click',e=>{if(!wrap.contains(e.target))box.hidden=true;});
document.addEventListener('keydown',e=>{if(e.key==='/'&&!/^(INPUT|TEXTAREA|SELECT)$/.test((document.activeElement||{}).tagName||'')){e.preventDefault();inp.focus();}});
})();"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_pick_elements_with_ids_and_the_whole_page() {
        let h = "<html><head><title>戦略設計 詳細</title></head><body><nav class=\"gnav\"><a id=\"nav\">案内</a></nav><main><h2 id=\"sec-rel\">関係</h2><table><tr id=\"REL-0001\"><td>REL-0001</td><td>隔離環境 → エンジン</td><td><div><div>入れ子</div></div></td></tr><tr id=\"REL-0002\"><td>REL-0002 &amp; 説明</td></tr></table><svg><text id=\"x\">図</text></svg><script>var a=1;</script></main></body></html>";
        let es = entries("/d/strategy/all", h);
        let ids: Vec<&str> = es.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["sec-rel", "REL-0001", "REL-0002", ""]);
        assert_eq!(es[1].text, "REL-0001 隔離環境 → エンジン 入れ子");
        assert_eq!(es[2].text, "REL-0002 & 説明");
        assert_eq!(es[0].page, "戦略設計 詳細");
        assert!(!es[3].text.contains("var a") && !es[3].text.contains("案内") && !es[3].text.contains("図"), "{}", es[3].text);
        let js = index_js(&es);
        assert!(js.starts_with("window.SDH_INDEX=[") && js.contains("\"i\":\"REL-0001\""), "{js}");
    }

    #[test]
    fn close_of_counts_nesting_and_ignores_longer_tag_names() {
        let h = "<tr id=a><td><track></track><tr>x</tr></td></tr>tail";
        assert_eq!(&h[..close_of(h, 0, "tr").unwrap()], "<tr id=a><td><track></track><tr>x</tr></td></tr>");
    }
}

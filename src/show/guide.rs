//! 設計資料の「？ 見方」。見出しと図ごとにボタンを置き、押すと、見る場所を 1 つずつ照らしながら順番に説明する
//! （初めて参加する開発者が、資料の読み方をページの上で覚えられるように）。
//! 案内の中身は guide.js の表（FIG：図の種類ごと、CARD：そのほかの図、SEC：見出しの id ごと、PAGE：資料の上の案内）に書く。
//! 図の種類は、図を作る側が data-g で示す。

/// 設計資料のページに足す、案内の見た目と動き。
pub fn guide_html() -> String {
    format!("<style>{CSS}</style><script>{JS}</script>")
}

const JS: &str = include_str!("guide.js");

const CSS: &str = "\
.gq{font:600 12px/1.5 inherit;font-family:inherit;font-size:12px;font-weight:600;line-height:1.5;border:1.5px solid var(--acc);background:var(--card);color:var(--acc);border-radius:999px;padding:0 9px;margin-left:10px;cursor:pointer;vertical-align:middle;white-space:nowrap}\
.gq:hover{background:var(--acc);color:var(--card)}.gq:focus-visible{outline:3px solid var(--accbg);outline-offset:2px}\
.ibar .gq{margin-left:0;border-color:var(--acc);color:var(--acc);font-weight:600}.ibar .gq:hover{background:var(--acc);color:var(--card)}figure>.gq{float:right;margin:0 0 6px 10px}\
.gq-page{margin-left:0;font-size:13.5px;font-weight:700;background:var(--acc);color:var(--card);padding:1px 11px}.gq-page:hover{background:var(--card);color:var(--acc)}\
.gd-hole{position:fixed;z-index:2147483000;border-radius:10px;border:3px solid #ffb000;box-shadow:0 0 0 200vmax rgba(10,14,20,.55);pointer-events:none;animation:gd-in .25s ease-out}.gd-hole.hit{animation:gd-hit .55s ease-out}\
@keyframes gd-in{from{box-shadow:0 0 0 200vmax rgba(10,14,20,0)}}@keyframes gd-hit{35%{border-color:#fff;outline:7px solid rgba(255,176,0,.55);outline-offset:3px}}@media (prefers-reduced-motion:reduce){.gd-hole,.gd-hole.hit{animation:none}}\
.gd-box{position:fixed;z-index:2147483001;width:min(420px,calc(100vw - 16px));box-sizing:border-box;background:var(--card);color:var(--fg);border-radius:12px;padding:12px 16px;box-shadow:0 10px 30px rgba(0,0,0,.35);font-size:15px;line-height:1.7;outline:none}\
.gd-h{display:flex;justify-content:space-between;gap:10px;font-size:13px;color:var(--mut)}.gd-h b{color:var(--acc)}.gd-box p{margin:6px 0 12px;word-break:auto-phrase}\
.gd-b{display:flex;gap:8px;justify-content:flex-end}.gd-b button{font:inherit;font-size:14px;border:1.5px solid var(--line);background:var(--card);color:var(--fg);border-radius:8px;padding:3px 12px;cursor:pointer}\
.gd-b .gd-x{margin-right:auto;border-color:transparent;color:var(--mut)}.gd-b .gd-n{background:var(--acc);border-color:var(--acc);color:var(--card);font-weight:700}.gd-b button:disabled{opacity:.35;cursor:default}\
@media print{.gq{display:none}}";

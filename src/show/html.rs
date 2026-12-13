//! 本文の HTML（sdh explain）。YAML の中身を、形式ごとの決まった図・表に起こす（1 ファイルで完結。ネットワークに出ない）。
//!
//! - 値は YAML に書かれたものだけを出す。言い換え・要約・推測はしない。
//! - 見出しや列の名前、閉じた語彙（02 の「閉じた語彙」）の意味は、sdh の形式の説明（docs/02）から取る。
//! - YAML のコメントは「補足：…」として、その要素の隣に出す（読む人に YAML を意識させないよう、出どころは書かない）。
//!   続けて書いた複数行のコメントは、1 つの補足にまとめる。
//! - `>` や `|` で複数行に書いた値は、元の行から箇条書きと改行を戻して出す（読み込んだ値では行が空白でつながるため）。
//! - 本文の要素には id を付ける。解説の台本と、要チェック項目のページが指す先になる。

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use super::explain::{Explain, json_str};
use super::{View, fingerprint, notes, parse_yaml};
use crate::spec::Spec;
use crate::yaml::{Kind, Node};

// ---------------------------------------------------------------- 文字の扱い

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// 文字の幅（em）。半角は 0.6、それ以外は 1。図の箱に収めるために使う。
fn text_em(s: &str) -> f64 {
    s.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum()
}

/// 幅 w（px）に収まる文字の大きさ（上限 max）。
fn fit(s: &str, w: f64, max: f64) -> f64 {
    let em = text_em(s).max(1.0);
    (w / em).min(max).max(7.0)
}

/// コード。/ の後ろで折り返せるようにする（表の列が 1 文字ずつ折り返されないように）。
fn code(s: &str) -> String {
    format!("<code>{}</code>", esc(s).replace('/', "/<wbr>"))
}

fn codes(v: &[String]) -> String {
    if v.is_empty() { "―".into() } else { v.iter().map(|x| code(x)).collect::<Vec<_>>().join(" ") }
}

fn or_dash(s: &str) -> String {
    if s.is_empty() { "―".into() } else { txt(s) }
}

// ---------------------------------------------------------------- 複数行の値（YAML の > と |）

thread_local! {
    /// 描いている工程成果物のファイルにある、複数行の値。値（読み込んだ後の文字列）から元の行を引く。
    static BLOCKS: RefCell<BTreeMap<String, Vec<String>>> = const { RefCell::new(BTreeMap::new()) };
}

/// 描く間だけ、ファイルの複数行の値を引けるようにする（抜けると空に戻す）。
struct BlocksGuard;

impl BlocksGuard {
    fn set(files: &[(String, String)]) -> BlocksGuard {
        let mut m = BTreeMap::new();
        for (p, t) in files {
            if p.ends_with(".yaml") || p.ends_with(".yml") {
                m.extend(block_lines(t));
            }
        }
        BLOCKS.with(|b| *b.borrow_mut() = m);
        BlocksGuard
    }
}

impl Drop for BlocksGuard {
    fn drop(&mut self) {
        BLOCKS.with(|b| b.borrow_mut().clear());
    }
}

/// 行末がブロックの指示子（`key: >-`・`- |` など）なら、`|`（改行を残す）かどうか。
fn block_indicator(head: &str) -> Option<bool> {
    let head = match head.find(" #") {
        Some(i) => head[..i].trim_end(),
        None => head,
    };
    let last = head.rsplit(' ').next()?;
    let mut cs = last.chars();
    let lit = match cs.next()? {
        '|' => true,
        '>' => false,
        _ => return None,
    };
    if !cs.all(|c| matches!(c, '+' | '-' | '0'..='9')) {
        return None;
    }
    let before = head[..head.len() - last.len()].trim_end();
    if before.is_empty() || before.ends_with(':') || before == "-" { Some(lit) } else { None }
}

/// YAML の `>` のつなぎ方（空の行は改行、ほかは空白でつなぐ）。
fn fold(lines: &[String]) -> String {
    let mut o = String::new();
    for l in lines {
        if l.is_empty() {
            o.push('\n');
        } else {
            if !o.is_empty() && !o.ends_with('\n') {
                o.push(' ');
            }
            o.push_str(l);
        }
    }
    o
}

/// ファイルの中の、2 行以上ある複数行の値。読み込んだ後の値 → 元の行（字下げを取ったもの）。
fn block_lines(text: &str) -> BTreeMap<String, Vec<String>> {
    let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let mut out = BTreeMap::new();
    let mut i = 0;
    while i < lines.len() {
        let head = lines[i].trim_start();
        let indent = lines[i].len() - head.len();
        let Some(lit) = block_indicator(head.trim_end()) else {
            i += 1;
            continue;
        };
        let mut body: Vec<String> = vec![];
        let mut j = i + 1;
        while j < lines.len() {
            let t = lines[j].trim_end();
            if t.is_empty() {
                body.push(String::new());
            } else if t.len() - t.trim_start().len() > indent {
                body.push(t.trim_start().to_string());
            } else {
                break;
            }
            j += 1;
        }
        while body.last().is_some_and(|x| x.is_empty()) {
            body.pop();
        }
        if body.iter().filter(|x| !x.is_empty()).count() > 1 {
            let key = if lit { body.join("\n") } else { fold(&body) };
            out.insert(key, body);
        }
        i = j;
    }
    out
}

/// 箇条書きの 1 項目として書いた行か（「(1)」「（1）」「①」「1.」「1）」「- 」「・」で始まる）。
fn is_item(l: &str) -> bool {
    if l.starts_with("- ") || l.starts_with('・') || l.starts_with(|c: char| ('①'..='⑳').contains(&c)) {
        return true;
    }
    let rest = l.strip_prefix('(').or_else(|| l.strip_prefix('（')).unwrap_or(l);
    let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return false;
    }
    let after = &rest[digits..];
    if rest.len() != l.len() {
        after.starts_with(')') || after.starts_with('）')
    } else {
        after.starts_with(". ") || after.starts_with('）')
    }
}

/// 日本語の約物（前後に空白を入れない文字）。
fn is_jp_punct(c: char) -> bool {
    "、。，．・：；！？（）「」『』【】〔〕［］｛｝〈〉《》…‥ー〜".contains(c)
}

/// 折り返した行をつなぐ。日本語の文字や約物の間には空白を入れず、英数字が隣り合うところだけ空白を入れる。
fn join_line(a: &mut String, b: &str) {
    let (Some(x), Some(y)) = (a.chars().last(), b.chars().next()) else {
        a.push_str(b);
        return;
    };
    if !is_jp_punct(x) && !is_jp_punct(y) && (x.is_ascii() || y.is_ascii()) {
        a.push(' ');
    }
    a.push_str(b);
}

/// 元の行を HTML にする。箇条書きの行は 1 項目ずつ並べ（印は書いたまま残す）、「。」で終わる行の次は改行する。
/// 「。」で終わらない行（文の途中で折り返した行）は、前の行につなぐ。
fn prose_html(lines: &[String]) -> String {
    // (箇条書きの項目か, 文)
    let mut blocks: Vec<(bool, String)> = vec![];
    let mut cut = true;
    for l in lines {
        if l.is_empty() {
            cut = true;
            continue;
        }
        let item = is_item(l);
        match blocks.last_mut() {
            Some((_, last)) if !cut && !item && !last.ends_with('。') => join_line(last, l),
            _ => blocks.push((item, l.clone())),
        }
        cut = false;
    }
    let mut o = String::new();
    let mut in_list = false;
    for (item, t) in &blocks {
        if *item && !in_list {
            o.push_str("<ul class=\"items\">");
        } else if !*item && in_list {
            o.push_str("</ul>");
        }
        in_list = *item;
        o.push_str(&if *item { format!("<li>{}</li>", esc(t)) } else { format!("<div class=\"ln\">{}</div>", esc(t)) });
    }
    if in_list {
        o.push_str("</ul>");
    }
    o
}

/// 値を HTML にする。複数行で書いた値なら、元の行から箇条書きと改行を戻す。
fn txt(s: &str) -> String {
    BLOCKS.with(|b| b.borrow().get(s.trim_end_matches('\n')).map(|ls| prose_html(ls))).unwrap_or_else(|| esc(s))
}

/// 要チェック項目の文。複数行で書いた値を中に引いていれば、その部分を囲みにして箇条書きと改行を戻す。
fn marked_txt(s: &str) -> String {
    let found = BLOCKS.with(|b| b.borrow().iter().filter(|(k, _)| s.contains(k.as_str())).max_by_key(|(k, _)| k.len()).map(|(k, v)| (k.clone(), v.clone())));
    let Some((k, ls)) = found else { return marked(s) };
    let at = s.find(&k).unwrap_or(0);
    let (before, after) = (&s[..at], &s[at + k.len()..]);
    // 「…」で囲んで引いているなら、括弧は囲みに置き換える
    let (before, after) = match (before.strip_suffix('「'), after.strip_prefix('」')) {
        (Some(b), Some(a)) => (b, a),
        _ => (before, after),
    };
    format!("{}<div class=\"quote\">{}</div>{}", marked(before), prose_html(&ls), marked(after))
}

/// 理由の欄。根拠（basis）があれば、理由の下に添える。
fn rationale_cell(rationale: &str, basis: &[crate::spec::Basis]) -> String {
    if basis.is_empty() {
        return or_dash(rationale);
    }
    format!("{}<div class=\"dim\">根拠　{}</div>", or_dash(rationale), esc(&crate::spec::basis_text(basis)))
}

fn num(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") }
}

// 閉じた語彙の意味（docs/02）。
fn reader_by(by: &str) -> &str {
    match by {
        "telescope" => "sdh コマンドが構文を解析して読む（望遠鏡）",
        "visual" => "AI が読み、結果をファイルに残す（目視）",
        _ => by,
    }
}

fn pattern_text(p: &str) -> &str {
    match p {
        "customer-supplier" => "顧客と供給者",
        "conformist" => "上流にそのまま従う",
        "anticorruption-layer" => "腐敗防止層（変換の層を挟む）",
        "open-host-service" => "公開したサービス",
        "published-language" => "公表した言語",
        "shared-kernel" => "共有の核",
        "partnership" => "協力関係",
        "separate-ways" => "別々の道",
        _ => "",
    }
}

fn source_text(s: &str) -> &str {
    match s {
        "raw" => "端数処理の前の値から計算し直す",
        "upstream" => "上流で丸めた値を受け取る",
        _ => "",
    }
}

fn status_text(s: &str) -> String {
    match s {
        "" => "書かない（本番前）".into(),
        "live" => "live（本番で稼働中）".into(),
        "deprecated" => "deprecated（廃止）".into(),
        x => esc(x),
    }
}

// ---------------------------------------------------------------- YAML の行（注記を引くため）

/// パスで YAML の木をたどる。数字は列の番号。
fn at<'a>(n: &'a Node, path: &[&str]) -> Option<&'a Node> {
    let mut cur = n;
    for p in path {
        cur = match cur.kind {
            Kind::Map => cur.get(p)?,
            Kind::Seq => cur.content.get(p.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(cur)
}

/// キーの行（Map のキーのノードの行）。
fn key_line(n: &Node, path: &[&str]) -> usize {
    let (last, parent) = match path.split_last() {
        Some((l, p)) => (l, p),
        None => return 0,
    };
    let Some(m) = at(n, parent) else { return 0 };
    if m.kind != Kind::Map {
        return 0;
    }
    m.pairs().find(|(k, _)| k.value == *last).map(|(k, _)| k.line).unwrap_or(0)
}

/// 1 つのファイル。注記を引くための YAML の木と行。
struct Src<'a> {
    node: Option<Node>,
    lines: Vec<&'a str>,
}

impl<'a> Src<'a> {
    fn new(path: &str, text: &'a str) -> Src<'a> {
        Src { node: parse_yaml(path, text), lines: text.split('\n').collect() }
    }
    /// キーに付いた注記。
    fn key_notes(&self, path: &[&str]) -> Vec<String> {
        match &self.node {
            Some(n) => notes(&self.lines, key_line(n, path)),
            None => vec![],
        }
    }
    /// 列の i 番目の要素に付いた注記。
    fn item_notes(&self, path: &[&str], i: usize) -> Vec<String> {
        let Some(n) = &self.node else { return vec![] };
        let Some(seq) = at(n, path) else { return vec![] };
        match seq.content.get(i) {
            Some(x) => notes(&self.lines, x.line),
            None => vec![],
        }
    }
}

/// 続けて書いたコメントの行を、1 つの補足にまとめる（文の途中で折り返した行はつなぎ、「。」で終わる行の次は改行する）。
fn note_body(ns: &[String], mark: &str) -> String {
    let mut ls = ns.to_vec();
    ls[0] = format!("{mark}{}", ls[0]);
    prose_html(&ls)
}

fn notes_html(ns: &[String]) -> String {
    if ns.is_empty() { String::new() } else { format!("<div class=\"note\">{}</div>", note_body(ns, "補足：")) }
}

fn inline_notes(ns: &[String]) -> String {
    if ns.is_empty() { String::new() } else { format!("<div class=\"inote\">{}</div>", note_body(ns, "※ ")) }
}

// ---------------------------------------------------------------- 書き手

struct W {
    o: String,
    targets: Vec<(String, String)>,
    /// 目次（節の見出し）
    toc: Vec<(String, String)>,
}

impl W {
    /// 要素に id を付け、解説が指せる場所として記録する。
    fn id(&mut self, id: &str, label: &str) -> String {
        if !self.targets.iter().any(|(t, _)| t == id) {
            self.targets.push((id.to_string(), label.to_string()));
        }
        format!(" id=\"{}\"", esc(id))
    }
    fn h2(&mut self, id: &str, title: &str) {
        let a = self.id(id, title);
        self.toc.push((id.to_string(), title.to_string()));
        self.o.push_str(&format!("<h2{a}>{}</h2>", esc(title)));
    }
    fn h3(&mut self, id: &str, title: &str) {
        let a = self.id(id, title);
        self.o.push_str(&format!("<h3{a}>{}</h3>", esc(title)));
    }
    /// id 付きの表の行。
    fn tr(&mut self, id: &str, label: &str, cells: &[String]) {
        let a = self.id(id, label);
        let mut row = format!("<tr{a}>");
        for c in cells {
            row.push_str(&format!("<td>{c}</td>"));
        }
        row.push_str("</tr>");
        self.o.push_str(&row);
    }
    fn table_head(&mut self, cols: &[&str]) {
        self.o.push_str("<div class=\"scroll\"><table><thead><tr>");
        for c in cols {
            self.o.push_str(&format!("<th>{}</th>", esc(c)));
        }
        self.o.push_str("</tr></thead><tbody>");
    }
    fn table_end(&mut self) {
        self.o.push_str("</tbody></table></div>");
    }
    fn p(&mut self, html: &str) {
        self.o.push_str(html);
    }
}

// ---------------------------------------------------------------- ページ

/// 書き出した HTML と、解説が指せる場所の一覧。
pub struct Rendered {
    pub html: String,
    pub targets: Vec<(String, String)>,
    /// 基点と見比べたときの、足した・変えた・消した要素の数（見比べないときは None）
    pub changes: Option<(usize, usize, usize)>,
}

/// HTML の 1 ページ（解説なし）。
pub fn page(s: &Spec, v: &View) -> String {
    render(s, v, None).html
}

/// 解説が指せる場所（id と見出し）。
pub fn targets(s: &Spec, v: &View) -> Vec<(String, String)> {
    render(s, v, None).targets
}

pub fn render(s: &Spec, v: &View, ex: Option<&Explain>) -> Rendered {
    let _blocks = BlocksGuard::set(&v.files);
    let mut w = W { o: String::new(), targets: vec![], toc: vec![] };

    // ファイルごとの本文
    let mut models_done = false;
    // 上から読んで分かる順（視野 → 戦略設計 → 流れ → 戦術設計 → 機能仕様 → 変更要求）に並べる
    // ただし、工程成果物の主役のファイル（model なら戦術設計、feature なら機能仕様）を先に置く
    let main: &[&str] = match v.bundle.split(':').next().unwrap_or("") {
        "model" => &["spec/contexts/", "spec/laws.yaml", "spec/polestars.yaml"],
        "feature" | "verify" => &["spec/features/"],
        "change" => &["spec/changes/"],
        _ => &[],
    };
    let rank = |p: &str| -> usize {
        if main.iter().any(|k| p.starts_with(k)) {
            return 0;
        }
        1 + ["spec/field.yaml", "spec/strategic/context-map.yaml", "spec/strategic/glossary.yaml", "spec/flows/", "spec/contexts/", "spec/laws.yaml", "spec/polestars.yaml", "spec/features/", "spec/changes/"]
            .iter()
            .position(|k| p.starts_with(k))
            .unwrap_or(9)
    };
    let mut ordered: Vec<&(String, String)> = v.files.iter().collect();
    ordered.sort_by(|a, b| rank(&a.0).cmp(&rank(&b.0)).then(a.0.cmp(&b.0)));
    for (path, text) in ordered {
        let src = Src::new(path, text);
        if s.field.as_ref().is_some_and(|d| &d.path == path) {
            field(&mut w, s, &src);
        } else if s.context_map.as_ref().is_some_and(|d| &d.path == path) {
            context_map(&mut w, s, &src);
        } else if s.glossary.as_ref().is_some_and(|d| &d.path == path) {
            glossary(&mut w, s, &src);
        } else if let Some(d) = s.flows.iter().find(|d| &d.path == path) {
            flow(&mut w, s, &d.value, &src);
        } else if s.models.iter().any(|d| &d.path == path) {
            if !models_done {
                models(&mut w, s, v);
                models_done = true;
            }
        } else if s.laws.as_ref().is_some_and(|d| &d.path == path) {
            laws(&mut w, s);
        } else if s.polestars.as_ref().is_some_and(|d| &d.path == path) {
            polestars(&mut w, s);
        } else if let Some(d) = s.features.iter().find(|d| &d.path == path) {
            feature(&mut w, &d.value, &src);
        } else if let Some(d) = s.changes.iter().find(|d| &d.path == path) {
            change(&mut w, &d.value);
        } else {
            other(&mut w, path, text, &src);
        }
    }

    // 原文
    w.h2("raw", "原文");
    for (p, t) in &v.files {
        w.p(&format!("<details><summary>{}</summary><pre>{}</pre></details>", esc(p), esc(t)));
    }

    let body = w.o;
    let toc: String = w
        .toc
        .iter()
        .map(|(id, l)| format!("<li><a href=\"#{}\">{}</a></li>", esc(id), esc(l)))
        .collect();
    let files: String = v.files.iter().map(|(p, _)| code(p)).collect::<Vec<_>>().join(" ");
    let b = esc(&bundle_name(&v.bundle));
    let how = signoff_word(&v.bundle);
    let player = ex.map(player).unwrap_or_default();
    let ex_note = if ex.is_some() {
        "<p class=\"exnote\">下の「解説を聞く」で、AI が作った解説を、本文の場所を指しながら読み上げます。解説は理解の助けです。判断の対象は本文です。</p>"
    } else {
        ""
    };
    let html = format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>{b} の{how}</title><style>{CSS}</style></head><body{}><div class=\"layout\"><nav class=\"toc\"><div class=\"tt\">目次</div><ol>{toc}</ol></nav><main>\
<h1>{b}<span class=\"sub\">{}（{how}）</span></h1><p class=\"files\">対象のファイル：{files}</p>{ex_note}{body}\
<footer>sdh が YAML から機械的に作成。表示の指紋 {}</footer></main></div>{player}</body></html>\n",
        if ex.is_some() { " class=\"has-player\"" } else { "" },
        purpose(&v.bundle),
        fingerprint(v)
    );
    Rendered { html, targets: w.targets, changes: None }
}

pub fn purpose(bundle: &str) -> &'static str {
    match bundle.split(':').next().unwrap_or("") {
        "field" => "sdh コマンドが検査するものと、検査の対象外と明記するもの",
        "strategy" => "業務をどう区切るかと、区切りどうしの関係",
        "model" => "業務の区切りごとの規則",
        "feature" => "機能ごとの要求と、合格の条件",
        "verify" => "機能仕様のとおりに実装して、テストが通ったか",
        "change" => "稼働中の仕様の、何を・なぜ変えるか",
        _ => "",
    }
}

/// `…` で囲んだ部分を <code> にする（ほかはエスケープする）。
fn marked(s: &str) -> String {
    let mut out = String::new();
    for (i, part) in s.split('`').enumerate() {
        if i % 2 == 1 {
            out.push_str(&format!("<code>{}</code>", esc(part)));
        } else {
            out.push_str(&esc(part));
        }
    }
    out
}

/// 工程成果物の日本語名（用語集の名前。ID の付く工程成果物は ID を後ろに付ける）。画面に出すときに使う。
pub fn bundle_name(bundle: &str) -> String {
    let (kind, id) = bundle.split_once(':').unwrap_or((bundle, ""));
    let name = match kind {
        "field" => "視野",
        "strategy" => "戦略設計",
        "model" => "戦術設計",
        "feature" => "機能仕様",
        "verify" => "実装と検証",
        "change" => "変更要求",
        _ => return bundle.to_string(),
    };
    if id.is_empty() { name.to_string() } else { format!("{name} {id}") }
}

/// 工程成果物の確かめ方（審査か承認）。
fn signoff_word(bundle: &str) -> &'static str {
    match bundle.split(':').next().unwrap_or("") {
        "field" | "strategy" => "審査",
        _ => "承認",
    }
}

// ---------------------------------------------------------------- 視野

fn field(w: &mut W, s: &Spec, src: &Src) {
    let Some(d) = &s.field else { return };
    let f = &d.value;
    let code_ = f.code.clone().unwrap_or_default();
    let maps = &code_.contexts;
    let titles: BTreeMap<&str, &str> = s.context_map.as_ref().map(|c| c.value.contexts.iter().map(|x| (x.name.as_str(), x.title.as_str())).collect()).unwrap_or_default();

    // 検査するフォルダー（図）
    w.h2("field-scope", "検査するフォルダー");
    w.p("<p class=\"lead2\">緑の枠の中のフォルダーにあるコードを、sdh コマンドが検査します。枠の中の箱は、コンテキスト（業務の区切り）です。点線の箱は、枠に含めているのに、どのコンテキストにも割り当てていないフォルダーです。中のコードは検査できず、「未観測」として報告に出ます。</p>");
    w.p(&notes_html(&src.key_notes(&["code", "include"])));
    w.p(&notes_html(&src.key_notes(&["code", "exclude"])));
    w.p(&format!("<div class=\"card\">{}</div>", scope_svg(f, &code_)));

    // コンテキストと置き場所（表）
    let mut ctxs: Vec<String> = f.contexts.clone();
    for m in maps {
        if !ctxs.contains(&m.context) {
            ctxs.push(m.context.clone());
        }
    }
    let mut layers: Vec<String> = vec![];
    for m in maps {
        if !layers.contains(&m.layer) {
            layers.push(m.layer.clone());
        }
    }
    w.h2("sec-field-contexts", "コンテキストと、コードの置き場所");
    w.p("<p class=\"lead2\">行がコンテキスト（業務の区切り）、列が層（コードを役割ごとに分けたもの）です。セルに書いたフォルダーのパターン（例 src/identity/domain/**）に一致するファイルを、その行のコンテキストの、その列の層のコードとして検査します。</p>");
    // 検査するコンテキスト（contexts）の補足は、コンテキストを並べたこの表の上に出す
    w.p(&notes_html(&src.key_notes(&["contexts"])));
    w.p(&notes_html(&src.key_notes(&["code", "contexts"])));
    let mut cols: Vec<&str> = vec!["コンテキスト"];
    cols.extend(layers.iter().map(|l| l.as_str()));
    w.table_head(&cols);
    for c in &ctxs {
        let listed = if f.contexts.contains(c) { "" } else { "<div class=\"inote\">検査するコンテキスト（contexts）に無い</div>" };
        let mut cells = vec![format!("<b>{}</b><div class=\"dim\">{}</div>{listed}", esc(c), esc(titles.get(c.as_str()).copied().unwrap_or("")))];
        for l in &layers {
            let mut cell = String::new();
            for (i, m) in maps.iter().enumerate().filter(|(_, m)| &m.context == c && &m.layer == l) {
                let id = format!("field-map-{}", i + 1);
                let a = w.id(&id, &format!("{c} の {l} の置き場所 {}", m.r#match));
                let ns = src.item_notes(&["code", "contexts"], i);
                cell.push_str(&format!("<div{a}>{}{}</div>", code(&m.r#match), inline_notes(&ns)));
            }
            cells.push(if cell.is_empty() { "<span class=\"dim\">―</span>".into() } else { cell });
        }
        w.tr(&format!("field-row-{c}"), &format!("コンテキスト {c}"), &cells);
    }
    w.table_end();

    // 読み方
    w.h2("sec-field-readers", "言語ごとのコードの読み方");
    w.p(&notes_html(&src.key_notes(&["code", "readers"])));
    if code_.readers.is_empty() {
        w.p("<p class=\"dim\">書かれていません。</p>");
    } else {
        w.table_head(&["言語", "読み方", "拡張子", "文字コード", "そのほか"]);
        for (i, r) in code_.readers.iter().enumerate() {
            let mut extra = vec![];
            if !r.tsconfig.is_empty() {
                extra.push(format!("tsconfig：{}", code(&r.tsconfig)));
            }
            if !r.format.is_empty() {
                extra.push(format!("format：{}", esc(&r.format)));
            }
            if !r.copybook_paths.is_empty() {
                extra.push(format!("copybook_paths：{}", codes(&r.copybook_paths)));
            }
            let ns = src.item_notes(&["code", "readers"], i);
            let cells = vec![
                format!("{}{}", esc(&r.lang), inline_notes(&ns)),
                esc(reader_by(&r.by)),
                codes(&r.extensions),
                if r.encoding.is_empty() { "utf-8（既定）".into() } else { esc(&r.encoding) },
                if extra.is_empty() { "―".into() } else { extra.join("<br>") },
            ];
            w.tr(&format!("field-reader-{}", r.lang), &format!("読み方 {}", r.lang), &cells);
        }
        w.table_end();
    }
    if !code_.names.is_empty() {
        w.h3("field-names", "名前を照合する規則");
        w.table_head(&["言語", "集約", "値オブジェクト", "プログラム名のパターン"]);
        for (i, n) in code_.names.iter().enumerate() {
            w.tr(&format!("field-name-{}", i + 1), "名前の規則", &[esc(&n.lang), or_dash(&n.aggregate), or_dash(&n.value_object), or_dash(&n.program)]);
        }
        w.table_end();
    }

    // 法則と流れ
    w.h2("field-laws", "使う法則と、検査する流れ");
    w.p(&notes_html(&src.key_notes(&["laws"])));
    w.p(&notes_html(&src.key_notes(&["flows"])));
    w.p(&format!("<table class=\"kv\"><tr><th>法則（laws）</th><td>{}</td></tr><tr><th>流れ（flows）</th><td>{}</td></tr></table>", codes(&f.laws), codes(&f.flows)));
    if let Some(se) = &f.search {
        w.p(&format!("<p>反例の探索の範囲：{}</p>", search_text(se)));
    }

    // 視野外（sdh コマンドの検査の対象外と明記するもの）
    w.h2("field-out", &format!("sdh コマンドが検査しないもの（視野外。{} 件）", f.out_of_field.len()));
    w.p("<p class=\"lead2\">このシステムの動作に関わるが、sdh コマンドが検査できないものです。sdh コマンドの結果に問題が無くても、ここに書いたものは検査していません。理由の欄で、なぜ検査できないかと、代わりにどこで確認するかを見てください。</p>");
    w.p(&notes_html(&src.key_notes(&["out_of_field"])));
    if f.out_of_field.is_empty() {
        w.p("<p class=\"dim\">ありません。</p>");
    } else {
        w.table_head(&["№", "検査しないもの", "理由と、代わりに確認する方法"]);
        for (i, o) in f.out_of_field.iter().enumerate() {
            let ns = src.item_notes(&["out_of_field"], i);
            w.tr(&format!("field-out-{}", i + 1), &format!("検査しないもの {}", i + 1), &[format!("{}", i + 1), format!("{}{}", txt(&o.item), inline_notes(&ns)), txt(&o.reason)]);
        }
        w.table_end();
    }
}

fn search_text(se: &crate::spec::FlowSearch) -> String {
    let mut v = vec![];
    if se.seed != 0 {
        v.push(format!("種 {}", se.seed));
    }
    if se.min_lines != 0 || se.max_lines != 0 {
        v.push(format!("明細 {}〜{} 件", se.min_lines, se.max_lines));
    }
    if se.min_value != 0.0 || se.max_value != 0.0 {
        v.push(format!("金額 {}〜{}", num(se.min_value), num(se.max_value)));
    }
    if se.trials != 0 {
        v.push(format!("{} 組", se.trials));
    }
    esc(&v.join("、"))
}

/// 検査するフォルダーの図。含める範囲・コンテキスト（層の有無）・対応の無い場所・除く範囲を、YAML の値だけで描く。
fn scope_svg(f: &crate::spec::Field, c: &crate::spec::FieldCode) -> String {
    let mut ctxs: Vec<&str> = f.contexts.iter().map(|x| x.as_str()).collect();
    for m in &c.contexts {
        if !ctxs.contains(&m.context.as_str()) {
            ctxs.push(&m.context);
        }
    }
    let mut layers: Vec<&str> = vec![];
    for m in &c.contexts {
        if !layers.contains(&m.layer.as_str()) {
            layers.push(&m.layer);
        }
    }
    let unmapped: Vec<&String> = c.include.iter().filter(|inc| !c.contexts.iter().any(|m| m.r#match.split('/').next() == inc.split('/').next())).collect();
    let per = 6usize.min(ctxs.len().max(1));
    let inner_w = 520.0;
    let bw = (inner_w - (per as f64 - 1.0) * 8.0) / per as f64;
    let bh = 34.0 + layers.len() as f64 * 17.0;
    let rows = ctxs.len().div_ceil(per).max(1);
    let um_h = if unmapped.is_empty() { 0.0 } else { 52.0 };
    let in_h = 40.0 + rows as f64 * (bh + 10.0) + um_h + 10.0;
    let ex_h = 34.0 + c.exclude.len().max(1) as f64 * 20.0;
    let total_w = 24.0 + inner_w + 28.0 + 200.0 + 16.0;
    let total_h = (in_h + 40.0).max(ex_h + 60.0);
    let mut o = format!("<svg viewBox=\"0 0 {total_w} {total_h}\" class=\"fig\" style=\"max-width:{total_w}px\" role=\"img\" aria-label=\"検査するフォルダーの図\">");
    // 含める
    o.push_str(&format!("<rect x=\"12\" y=\"12\" width=\"{}\" height=\"{in_h}\" rx=\"10\" class=\"in\"/>", inner_w + 24.0));
    let inc = format!("含める：{}", c.include.join("　"));
    o.push_str(&format!("<text x=\"24\" y=\"36\" class=\"th\" style=\"font-size:{:.1}px\">{}</text>", fit(&inc, inner_w, 14.0), esc(&inc)));
    for (i, ctx) in ctxs.iter().enumerate() {
        let x = 24.0 + (i % per) as f64 * (bw + 8.0);
        let y = 48.0 + (i / per) as f64 * (bh + 10.0);
        o.push_str(&format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{bw:.1}\" height=\"{bh:.1}\" rx=\"6\" class=\"ctx\"/>"));
        o.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" class=\"tc\" style=\"font-size:{:.1}px\">{}</text>", x + bw / 2.0, y + 20.0, fit(ctx, bw - 10.0, 13.0), esc(ctx)));
        for (j, l) in layers.iter().enumerate() {
            let has = c.contexts.iter().any(|m| m.context == *ctx && m.layer == *l);
            let ly = y + 28.0 + j as f64 * 17.0;
            o.push_str(&format!("<rect x=\"{:.1}\" y=\"{ly:.1}\" width=\"{:.1}\" height=\"14\" rx=\"3\" class=\"{}\"/>", x + 5.0, bw - 10.0, if has { "lay" } else { "lay-no" }));
            o.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" class=\"tl\" style=\"font-size:{:.1}px\">{}</text>", x + bw / 2.0, ly + 11.0, fit(l, bw - 14.0, 10.5), esc(l)));
        }
    }
    if !unmapped.is_empty() {
        let y = 48.0 + rows as f64 * (bh + 10.0);
        let uw = (inner_w - (unmapped.len() as f64 - 1.0) * 8.0) / unmapped.len() as f64;
        for (i, u) in unmapped.iter().enumerate() {
            let x = 24.0 + i as f64 * (uw + 8.0);
            let t = format!("{u}：対応なし → 未観測");
            o.push_str(&format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{uw:.1}\" height=\"40\" rx=\"6\" class=\"un\"/>"));
            o.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" class=\"tc\" style=\"font-size:{:.1}px\">{}</text>", x + uw / 2.0, y + 25.0, fit(&t, uw - 12.0, 13.0), esc(&t)));
        }
    }
    // 除く
    let ex_x = 24.0 + inner_w + 28.0;
    o.push_str(&format!("<rect x=\"{ex_x}\" y=\"12\" width=\"200\" height=\"{ex_h}\" rx=\"10\" class=\"ex\"/>"));
    o.push_str(&format!("<text x=\"{}\" y=\"36\" class=\"th\">除く</text>", ex_x + 12.0));
    if c.exclude.is_empty() {
        o.push_str(&format!("<text x=\"{}\" y=\"58\" class=\"tm\">なし</text>", ex_x + 12.0));
    }
    for (i, e) in c.exclude.iter().enumerate() {
        o.push_str(&format!("<text x=\"{}\" y=\"{}\" class=\"tm\" style=\"font-size:{:.1}px\">{}</text>", ex_x + 12.0, 58.0 + i as f64 * 20.0, fit(e, 176.0, 12.5), esc(e)));
    }
    let oy = ex_h + 24.0;
    o.push_str(&format!("<rect x=\"{ex_x}\" y=\"{oy}\" width=\"200\" height=\"44\" rx=\"10\" class=\"ex\"/>"));
    o.push_str(&format!("<text x=\"{}\" y=\"{}\" class=\"tm\">検査しないもの {} 件（下の表）</text>", ex_x + 12.0, oy + 27.0, f.out_of_field.len()));
    o.push_str("</svg>");
    o
}

// ---------------------------------------------------------------- 戦略設計

fn context_map(w: &mut W, s: &Spec, src: &Src) {
    let Some(d) = &s.context_map else { return };
    let cm = &d.value;

    w.h2("cm-map", "コンテキスト図");
    if cm.relations.is_empty() {
        w.p("<p class=\"lead2\">関係（relations）が書かれていないので、矢印はありません。</p>");
    } else {
        w.p("<p class=\"lead2\">矢印は、上流（言葉や値を決める側）から下流（受け取る側）へ向きます。矢印の文字は関係の ID で、型は下の「関係」の表にあります。</p>");
    }
    w.p(&format!("<div class=\"card\">{}</div>", map_svg(s)));

    w.h2("sec-cm-contexts", &format!("コンテキスト（{} つ）", cm.contexts.len()));
    w.p(&notes_html(&src.key_notes(&["contexts"])));
    w.table_head(&["名前", "見出しと受け持ち", "状態", "役割", "層"]);
    for (i, c) in cm.contexts.iter().enumerate() {
        let ns = src.item_notes(&["contexts"], i);
        let cells = vec![format!("<b>{}</b>", esc(&c.name)), format!("{}{}", or_dash(&c.title), inline_notes(&ns)), status_text(&c.status), or_dash(&c.role), esc(&c.layers.join(", "))];
        w.tr(&format!("cm-ctx-{}", c.name), &format!("コンテキスト {}", c.name), &cells);
    }
    w.table_end();

    w.h2("sec-cm-relations", &format!("関係（{} 件）", cm.relations.len()));
    w.p(&notes_html(&src.key_notes(&["relations"])));
    if cm.relations.is_empty() {
        w.p("<p class=\"dim\">ありません。</p>");
    } else {
        w.table_head(&["ID", "上流 → 下流", "型", "通る値", "状態"]);
        for (i, r) in cm.relations.iter().enumerate() {
            let ns = src.item_notes(&["relations"], i);
            let pt = pattern_text(&r.pattern);
            let cells = vec![
                format!("{}{}", code(&r.id), inline_notes(&ns)),
                format!("{} → {}", esc(&r.upstream), esc(&r.downstream)),
                format!("{}{}", esc(&r.pattern), if pt.is_empty() { String::new() } else { format!("<div class=\"dim\">{pt}</div>") }),
                codes(&r.carries),
                status_text(&r.status),
            ];
            w.tr(&format!("rel-{}", r.id), &format!("関係 {}", r.id), &cells);
        }
        w.table_end();
        let trs: Vec<_> = cm.relations.iter().flat_map(|r| r.translations.iter().map(move |t| (r, t))).collect();
        if !trs.is_empty() {
            w.h2("sec-cm-translations", &format!("変換（{} 件）", trs.len()));
            w.p("<p class=\"lead2\">値がコンテキストをまたぐときの、変換の規則です。前後で変わる項目に色を付けています。</p>");
            w.table_head(&["ID", "関係", "値", "計算の元", "前 → 後", "理由"]);
            for (r, t) in trs {
                let keys: BTreeSet<&String> = t.from.keys().chain(t.to.keys()).collect();
                let change: String = keys
                    .iter()
                    .map(|k| {
                        let (a, b) = (t.from.get(*k).map_or("―", |v| v), t.to.get(*k).map_or("―", |v| v));
                        let cls = if a != b { " class=\"chg\"" } else { "" };
                        format!("<div{cls}>{}：{} → {}</div>", esc(k), esc(a), esc(b))
                    })
                    .collect();
                let st = source_text(&t.source);
                let cells = vec![
                    code(&t.id),
                    format!("{}（{} → {}）", code(&r.id), esc(&r.upstream), esc(&r.downstream)),
                    esc(&t.value),
                    format!("{}{}", esc(&t.source), if st.is_empty() { String::new() } else { format!("<div class=\"dim\">{st}</div>") }),
                    change,
                    rationale_cell(&t.rationale, &t.basis),
                ];
                w.tr(&format!("tr-{}", t.id), &format!("変換 {}", t.id), &cells);
            }
            w.table_end();
        }
    }
}

/// コンテキスト図。上流から下流へ段を付けて並べる。関係が無ければ折り返して並べる。
fn map_svg(s: &Spec) -> String {
    let Some(d) = &s.context_map else { return String::new() };
    let ctxs: Vec<&str> = d.value.contexts.iter().map(|c| c.name.as_str()).collect();
    let rels = &d.value.relations;
    let (bw, bh, gx, gy) = (150.0, 44.0, 110.0, 22.0);
    let mut pos: Vec<(f64, f64)> = vec![];
    let (w, h);
    if rels.is_empty() {
        let per = 4usize;
        for i in 0..ctxs.len() {
            pos.push((16.0 + (i % per) as f64 * (bw + 20.0), 16.0 + (i / per) as f64 * (bh + gy)));
        }
        w = 16.0 + per.min(ctxs.len().max(1)) as f64 * (bw + 20.0);
        h = 16.0 + ctxs.len().div_ceil(per).max(1) as f64 * (bh + gy);
    } else {
        let idx = |n: &str| ctxs.iter().position(|c| *c == n);
        let mut level = vec![0usize; ctxs.len()];
        for _ in 0..ctxs.len() {
            for r in rels {
                if let (Some(u), Some(dn)) = (idx(&r.upstream), idx(&r.downstream))
                    && level[dn] <= level[u]
                    && level[u] + 1 < ctxs.len()
                {
                    level[dn] = level[u] + 1;
                }
            }
        }
        let maxl = level.iter().copied().max().unwrap_or(0);
        let mut row = vec![0usize; maxl + 1];
        // 上に曲げる矢印のための余白
        let top = if maxl >= 2 { 16.0 + bh / 2.0 + 20.0 * maxl as f64 } else { 16.0 };
        for l in &level {
            pos.push((16.0 + *l as f64 * (bw + gx), top + row[*l] as f64 * (bh + gy)));
            row[*l] += 1;
        }
        w = 16.0 + (maxl + 1) as f64 * (bw + gx) - gx + 16.0;
        h = top + *row.iter().max().unwrap_or(&1) as f64 * (bh + gy);
    }
    let mut o = format!(
        "<svg viewBox=\"0 0 {w} {h}\" class=\"fig\" style=\"max-width:{w}px\" role=\"img\" aria-label=\"コンテキスト図\"><defs><marker id=\"ar\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"arh\"/></marker></defs>"
    );
    for r in rels {
        let (Some(u), Some(dn)) = (ctxs.iter().position(|c| *c == r.upstream), ctxs.iter().position(|c| *c == r.downstream)) else { continue };
        let ((x1, y1), (x2, y2)) = (pos[u], pos[dn]);
        let (sx, ex) = if x2 > x1 { (x1 + bw, x2) } else { (x1, x2 + bw) };
        let (sy, ey) = (y1 + bh / 2.0, y2 + bh / 2.0);
        // 同じ行で、間に箱をはさむ矢印は、上に曲げて箱を避ける
        let span = ((x2 - x1).abs() / (bw + gx)).round();
        let bend = if (y1 - y2).abs() < 1.0 && span > 1.0 { bh / 2.0 + 20.0 * span } else { 0.0 };
        let (cx, cy) = ((sx + ex) / 2.0, (sy + ey) / 2.0 - bend * 2.0);
        let (lx, ly) = ((sx + ex) / 2.0, (sy + ey) / 2.0 - bend - 6.0);
        o.push_str(&format!(
            "<path d=\"M{sx},{sy} Q{cx},{cy} {ex},{ey}\" fill=\"none\" class=\"edge\" marker-end=\"url(#ar)\"/><text x=\"{lx}\" y=\"{ly}\" class=\"el\">{}</text>",
            esc(&r.id)
        ));
    }
    for (i, c) in ctxs.iter().enumerate() {
        let (x, y) = pos[i];
        o.push_str(&format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"{bw}\" height=\"{bh}\" rx=\"6\" class=\"ctx\"/><text x=\"{}\" y=\"{}\" class=\"tc\" style=\"font-size:{:.1}px\">{}</text>",
            x + bw / 2.0,
            y + bh / 2.0 + 5.0,
            fit(c, bw - 12.0, 14.0),
            esc(c)
        ));
    }
    o.push_str("</svg>");
    o
}

fn glossary(w: &mut W, s: &Spec, src: &Src) {
    let Some(d) = &s.glossary else { return };
    let g = &d.value;
    w.h2("sec-glossary", &format!("業務の言葉（{} 語）", g.terms.len()));
    w.p("<p class=\"lead2\">同じ言葉がコンテキストによって違う意味になるときは、意味を並べて書きます。</p>");
    w.p(&notes_html(&src.key_notes(&["terms"])));
    let mut ctxs: Vec<&str> = vec![];
    for t in &g.terms {
        for m in &t.meanings {
            if !ctxs.contains(&m.context.as_str()) {
                ctxs.push(&m.context);
            }
        }
    }
    let mut cols = vec!["言葉", "コードの名前"];
    cols.extend(ctxs.iter().copied());
    w.table_head(&cols);
    for (i, t) in g.terms.iter().enumerate() {
        let ns = src.item_notes(&["terms"], i);
        let mut cells = vec![format!("<b>{}</b>{}", esc(&t.term), inline_notes(&ns)), if t.code_name.is_empty() { "―".into() } else { code(&t.code_name) }];
        for c in &ctxs {
            let defs: Vec<String> = t.meanings.iter().filter(|m| m.context == *c).map(|m| txt(&m.definition)).collect();
            cells.push(if defs.is_empty() { "<span class=\"dim\">―</span>".into() } else { defs.join("<br>") });
        }
        w.tr(&format!("term-{}", t.term), &format!("言葉 {}", t.term), &cells);
    }
    w.table_end();
}

fn flow(w: &mut W, s: &Spec, fl: &crate::spec::Flow, src: &Src) {
    w.h2(&format!("flow-{}", fl.id), &format!("流れ {}：{}", fl.id, fl.title));
    w.p(&notes_html(&src.key_notes(&["steps"])));
    w.p(&format!("<p class=\"lead2\">運ぶ値：{}　状態：{}</p>", code(&fl.carries), status_text(&fl.status)));
    // 道筋の図。段と段の間に、関係と変換（変わる項目）を書く。
    let rels: BTreeMap<&str, &crate::spec::Relation> = s.context_map.as_ref().map(|c| c.value.relations.iter().map(|r| (r.id.as_str(), r)).collect()).unwrap_or_default();
    let n = fl.steps.len().max(1);
    let (bw, bh, gap) = (130.0, 52.0, 150.0);
    let total_w = 16.0 + n as f64 * bw + (n as f64 - 1.0) * gap + 16.0;
    let most = fl.steps.iter().filter_map(|st| rels.get(st.via.as_str())).map(|r| r.translations.iter().filter(|t| t.value == fl.carries).count()).max().unwrap_or(0);
    let fh = 84.0 + most as f64 * 16.0;
    let mut o = format!(
        "<svg viewBox=\"0 0 {total_w} {fh}\" class=\"fig\" style=\"max-width:{total_w}px\" role=\"img\" aria-label=\"流れの図\"><defs><marker id=\"ar2\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"arh\"/></marker></defs>"
    );
    for (i, st) in fl.steps.iter().enumerate() {
        let x = 16.0 + i as f64 * (bw + gap);
        o.push_str(&format!("<rect x=\"{x}\" y=\"20\" width=\"{bw}\" height=\"{bh}\" rx=\"6\" class=\"ctx\"/>"));
        o.push_str(&format!("<text x=\"{}\" y=\"42\" class=\"tc\" style=\"font-size:{:.1}px\">{}</text>", x + bw / 2.0, fit(&st.context, bw - 12.0, 14.0), esc(&st.context)));
        if !st.produces.is_empty() {
            o.push_str(&format!("<text x=\"{}\" y=\"60\" class=\"tl\" style=\"font-size:{:.1}px\">{}</text>", x + bw / 2.0, fit(&st.produces, bw - 12.0, 11.0), esc(&st.produces)));
        }
        if i > 0 {
            let x0 = x - gap;
            o.push_str(&format!("<line x1=\"{x0}\" y1=\"46\" x2=\"{x}\" y2=\"46\" class=\"edge\" marker-end=\"url(#ar2)\"/>"));
            o.push_str(&format!("<text x=\"{}\" y=\"38\" class=\"el\">{}</text>", x0 + gap / 2.0, esc(&st.via)));
            if let Some(r) = rels.get(st.via.as_str()) {
                let mut ly = 92.0;
                for t in r.translations.iter().filter(|t| t.value == fl.carries) {
                    let ch: Vec<String> = t.from.keys().chain(t.to.keys()).collect::<BTreeSet<_>>().into_iter().filter(|k| t.from.get(*k) != t.to.get(*k)).map(|k| format!("{k}: {}→{}", t.from.get(k).map_or("―", |v| v), t.to.get(k).map_or("―", |v| v))).collect();
                    let label = format!("{} {}", t.id, if ch.is_empty() { "変化なし".into() } else { ch.join(", ") });
                    o.push_str(&format!("<text x=\"{}\" y=\"{ly}\" class=\"tchg\" style=\"font-size:{:.1}px\">{}</text>", x0 + gap / 2.0, fit(&label, gap + bw - 10.0, 11.0), esc(&label)));
                    ly += 16.0;
                }
            }
        }
    }
    o.push_str("</svg>");
    w.p(&format!("<div class=\"card\">{o}</div>"));
    w.h3(&format!("sec-e2e-{}", fl.id), "通しの約束（端から端まで守る約束）");
    w.p(&notes_html(&src.key_notes(&["end_to_end"])));
    if fl.end_to_end.is_empty() {
        w.p("<p class=\"dim\">ありません。</p>");
    } else {
        w.table_head(&["ID", "約束", "許容差", "理由"]);
        for (i, p) in fl.end_to_end.iter().enumerate() {
            let ns = src.item_notes(&["end_to_end"], i);
            w.tr(&format!("e2e-{}", p.id), &format!("通しの約束 {}", p.id), &[code(&p.id), format!("{}{}", txt(&p.statement), inline_notes(&ns)), num(p.tolerance), or_dash(&p.rationale)]);
        }
        w.table_end();
    }
    if let Some(se) = &fl.search {
        w.p(&format!("<p>反例の探索の範囲：{}</p>", search_text(se)));
    }
}

// ---------------------------------------------------------------- 戦術設計

fn models(w: &mut W, s: &Spec, v: &View) {
    let ms: Vec<&crate::spec::Doc<crate::spec::Model>> = s.models.iter().filter(|d| v.files.iter().any(|(p, _)| p == &d.path)).collect();
    // 値の規約の比較（コンテキストをまたいで、同じ値オブジェクトの規約を並べる）
    let mut rows: Vec<(String, String, BTreeMap<String, String>)> = vec![];
    let mut keys: Vec<String> = vec![];
    for d in &ms {
        for vo in &d.value.value_objects {
            for k in vo.convention.keys() {
                if !keys.contains(k) {
                    keys.push(k.clone());
                }
            }
            rows.push((vo.name.clone(), d.value.context.clone(), vo.convention.clone()));
        }
    }
    if !rows.is_empty() {
        w.h2("sec-vo-compare", "値の規約の比較");
        w.p("<p class=\"lead2\">同じ値オブジェクトの規約を、コンテキストごとに並べます。コンテキストによって違うセルに色を付けています。</p>");
        let mut cols = vec!["値オブジェクト", "コンテキスト"];
        cols.extend(keys.iter().map(|k| k.as_str()));
        w.table_head(&cols);
        rows.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        for (name, ctx, conv) in &rows {
            let mut cells = vec![format!("<b>{}</b>", esc(name)), esc(ctx)];
            for k in &keys {
                let val = conv.get(k).cloned().unwrap_or_default();
                let differs = rows.iter().filter(|r| &r.0 == name).any(|r| r.2.get(k).cloned().unwrap_or_default() != val);
                cells.push(if differs { format!("<span class=\"chg\">{}</span>", or_dash(&val)) } else { or_dash(&val) });
            }
            w.tr(&format!("vo-{ctx}-{name}"), &format!("値 {name}（{ctx}）"), &cells);
        }
        w.table_end();
    }
    for d in ms {
        let m = &d.value;
        let text = v.files.iter().find(|(p, _)| p == &d.path).map(|(_, t)| t.as_str()).unwrap_or("");
        let src = Src::new(&d.path, text);
        w.h2(&format!("model-{}", m.context), &format!("コンテキスト {} の戦術設計", m.context));
        w.p(&notes_html(&src.key_notes(&["context"])));
        for (ai, a) in m.aggregates.iter().enumerate() {
            w.h3(&format!("agg-{}-{}", m.context, a.name), &format!("集約 {}", a.name));
            w.p(&inline_notes(&src.item_notes(&["aggregates"], ai)));
            // 遷移と終端の状態は、書いてある集約にだけ行を足す
            let mut transitions = String::new();
            let moves: Vec<String> =
                a.commands.iter().filter(|c| !c.to.is_empty()).map(|c| format!("{}：{} → {}", code(&c.name), codes(&c.from), code(&c.to))).collect();
            if !moves.is_empty() {
                transitions.push_str(&format!("<tr><th>遷移（操作：遷移元 → 遷移先）</th><td>{}</td></tr>", moves.join("<br>")));
            }
            if !a.terminal.is_empty() {
                transitions.push_str(&format!("<tr><th>終端の状態</th><td>{}</td></tr>", a.terminal.iter().map(|x| code(x)).collect::<Vec<_>>().join("・")));
            }
            w.p(&format!(
                "<table class=\"kv\"><tr><th>根</th><td>{}</td></tr><tr><th>状態</th><td>{}</td></tr><tr><th>操作 → 出来事</th><td>{}</td></tr>{}</table>",
                or_dash(&a.root),
                if a.states.is_empty() { "―".into() } else { a.states.iter().map(|x| code(x)).collect::<Vec<_>>().join("・") },
                if a.commands.is_empty() {
                    "―".into()
                } else {
                    a.commands.iter().map(|c| format!("{} → {}", code(&c.name), codes(&c.emits))).collect::<Vec<_>>().join("<br>")
                },
                transitions
            ));
            if !a.invariants.is_empty() {
                w.table_head(&["不変条件", "決まり", "理由"]);
                for (ii, inv) in a.invariants.iter().enumerate() {
                    let p = ai.to_string();
                    let ns = src.item_notes(&["aggregates", &p, "invariants"], ii);
                    w.tr(&format!("inv-{}", inv.id), &format!("不変条件 {}", inv.id), &[code(&inv.id), format!("{}{}", txt(&inv.statement), inline_notes(&ns)), rationale_cell(&inv.rationale, &inv.basis)]);
                }
                w.table_end();
            }
        }
        if !m.events.is_empty() {
            w.h3(&format!("sec-ev-{}", m.context), "出来事（イベント）");
            w.table_head(&["名前", "版", "公開", "項目"]);
            for e in &m.events {
                let fields = e.fields.iter().map(|f| format!("{}：{}", esc(&f.name), esc(&f.r#type))).collect::<Vec<_>>().join("<br>");
                w.tr(&format!("ev-{}-{}", m.context, e.name), &format!("出来事 {}", e.name), &[code(&e.name), if e.version == 0 { "―".into() } else { e.version.to_string() }, if e.published { "公開する".into() } else { "しない".into() }, if fields.is_empty() { "―".into() } else { fields }]);
            }
            w.table_end();
        }
        if !m.policies.is_empty() {
            w.h3(&format!("sec-pol-{}", m.context), "方針");
            w.table_head(&["ID", "名前", "方針", "順序", "理由"]);
            for (pi, p) in m.policies.iter().enumerate() {
                let ns = src.item_notes(&["policies"], pi);
                let order = match &p.order {
                    Some(o) => {
                        let mut v = vec![];
                        if !o.before.is_empty() {
                            v.push(format!("{} より前", codes(&o.before)));
                        }
                        if !o.after.is_empty() {
                            v.push(format!("{} より後", codes(&o.after)));
                        }
                        v.join("<br>")
                    }
                    None => "―".into(),
                };
                w.tr(&format!("pol-{}", p.id), &format!("方針 {}", p.id), &[code(&p.id), esc(&p.name), format!("{}{}", txt(&p.statement), inline_notes(&ns)), order, rationale_cell(&p.rationale, &p.basis)]);
            }
            w.table_end();
        }
    }
}

fn laws(w: &mut W, s: &Spec) {
    let Some(d) = &s.laws else { return };
    w.h2("sec-laws", &format!("この案件だけの法則（{} 件）", d.value.laws.len()));
    w.table_head(&["ID", "法則", "禁じること", "理由", "違反のときの問い"]);
    for l in &d.value.laws {
        let forbid = match &l.forbid {
            Some(f) => {
                let side = |m: &BTreeMap<String, String>| m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", ");
                format!("種類 {}<br>主語 {}<br>述語 {}<br>目的語 {}", esc(&f.kind), esc(&side(&f.subject)), esc(&f.predicate), or_dash(&side(&f.object)))
            }
            None => "―".into(),
        };
        w.tr(&format!("law-{}", l.id), &format!("法則 {}", l.id), &[code(&l.id), txt(&l.title), forbid, or_dash(&l.rationale), or_dash(&l.question)]);
    }
    w.table_end();
}

fn polestars(w: &mut W, s: &Spec) {
    let Some(d) = &s.polestars else { return };
    w.h2("sec-polestars", "北極星（真似てよいコード）");
    w.table_head(&["型", "コード"]);
    for (i, p) in d.value.polestars.iter().enumerate() {
        w.tr(&format!("polestar-{}", i + 1), &format!("北極星 {}", p.pattern), &[esc(&p.pattern), code(&p.path)]);
    }
    w.table_end();
}

// ---------------------------------------------------------------- 機能仕様・変更要求

fn feature(w: &mut W, f: &crate::spec::Feature, src: &Src) {
    w.h2(&format!("feat-{}", f.id), &format!("機能仕様 {}：{}", f.id, f.title));
    w.p(&notes_html(&src.key_notes(&["requirements"])));
    for (i, r) in f.requirements.iter().enumerate() {
        w.h3(&format!("req-{}", r.id), &format!("要求 {}", r.id));
        w.p(&inline_notes(&src.item_notes(&["requirements"], i)));
        let touches = match &r.touches {
            Some(t) => format!("コンテキスト {}　要素 {}　流れ {}", or_dash(&t.context), codes(&t.elements), codes(&t.flows)),
            None => "―".into(),
        };
        w.p(&format!("<table class=\"kv\"><tr><th>要求</th><td>{}</td></tr><tr><th>理由</th><td>{}</td></tr><tr><th>触れるもの</th><td>{touches}</td></tr></table>", txt(&r.ears), rationale_cell(&r.rationale, &r.basis)));
        let acs: Vec<&crate::spec::Acceptance> = f.acceptance.iter().filter(|a| a.requirement == r.id).collect();
        if !acs.is_empty() {
            w.table_head(&["受入基準", "前提", "操作", "結果"]);
            for a in acs {
                w.tr(&format!("ac-{}", a.id), &format!("受入基準 {}", a.id), &[code(&a.id), txt(&a.given), txt(&a.when), txt(&a.then)]);
            }
            w.table_end();
        }
    }
    let orphan: Vec<&crate::spec::Acceptance> = f.acceptance.iter().filter(|a| !f.requirements.iter().any(|r| r.id == a.requirement)).collect();
    if !orphan.is_empty() {
        w.h3(&format!("sec-ac-other-{}", f.id), "要求の無い受入基準");
        w.table_head(&["受入基準", "要求", "前提", "操作", "結果"]);
        for a in orphan {
            w.tr(&format!("ac-{}", a.id), &format!("受入基準 {}", a.id), &[code(&a.id), code(&a.requirement), txt(&a.given), txt(&a.when), txt(&a.then)]);
        }
        w.table_end();
    }
}

fn change(w: &mut W, c: &crate::spec::Change) {
    w.h2(&format!("chg-{}", c.id), &format!("変更要求 {}：{}", c.id, c.title));
    let kind = match c.kind.as_str() {
        "add" => "add（追加）",
        "modify" => "modify（変更）",
        "shrink" => "shrink（縮小）",
        "remove" => "remove（削除）",
        x => x,
    };
    w.p(&format!(
        "<table class=\"kv\"><tr><th>種類</th><td>{}</td></tr><tr><th>原因の種類</th><td>{}</td></tr><tr><th>出典</th><td>{}</td></tr><tr><th>影響する要素</th><td>{}</td></tr><tr><th>理由</th><td>{}</td></tr></table>",
        esc(kind),
        or_dash(&super::cause_label(&c.cause)),
        codes(&c.sources),
        codes(&c.affects),
        or_dash(&c.rationale)
    ));
}

/// 形を決めていないファイル（Markdown など）。YAML なら木の形のまま、そうでなければ原文を出す。
fn other(w: &mut W, path: &str, text: &str, src: &Src) {
    w.h2(&format!("file-{path}"), path);
    match &src.node {
        Some(n) => {
            let t = tree(&src.lines, n);
            w.p(&t);
        }
        None => w.p(&format!("<pre>{}</pre>", esc(text))),
    }
}

/// YAML の木を、コメントも含めてそのまま出す。
fn tree(lines: &[&str], n: &Node) -> String {
    match n.kind {
        Kind::Map => {
            let mut o = String::from("<div class=\"tree\">");
            for (k, v) in n.pairs() {
                for c in notes(lines, k.line) {
                    o.push_str(&format!("<div class=\"cm\"># {}</div>", esc(&c)));
                }
                let inner = if matches!(v.kind, Kind::Map | Kind::Seq) && !v.content.is_empty() { tree(lines, v) } else { format!(" {}", esc(&v.value)) };
                o.push_str(&format!("<div><span class=\"k\">{}</span>{inner}</div>", esc(&k.value)));
            }
            o.push_str("</div>");
            o
        }
        Kind::Seq => {
            if n.content.iter().all(|x| x.kind == Kind::Scalar) {
                let vals: Vec<&str> = n.content.iter().map(|x| x.value.as_str()).collect();
                return format!(" {}", esc(&vals.join(", ")));
            }
            let mut o = String::from("<ol class=\"tl\">");
            for x in &n.content {
                o.push_str(&format!("<li>{}</li>", tree(lines, x)));
            }
            o.push_str("</ol>");
            o
        }
        _ => format!(" {}", esc(&n.value)),
    }
}

// ---------------------------------------------------------------- 解説の再生

fn player(e: &Explain) -> String {
    let mut steps = String::from("[");
    for (i, st) in e.steps.iter().enumerate() {
        if i > 0 {
            steps.push(',');
        }
        steps.push_str(&format!("{{\"t\":{},\"w\":{},\"x\":{},\"a\":{}}}", json_str(&st.target), json_str(&st.who), json_str(&st.text), json_str(&if st.audio.is_empty() { String::new() } else { format!("/{}", st.audio) })));
    }
    steps.push(']');
    let mut voices = String::from("{");
    let used: BTreeSet<&str> = e.steps.iter().map(|s| s.who.as_str()).collect();
    // 話す人は、台本に初めて出てくる順に並べる（ふつう、説明する人が先）
    let mut order: Vec<&str> = vec![];
    for st in &e.steps {
        if !order.contains(&st.who.as_str()) {
            order.push(&st.who);
        }
    }
    let cast_list: Vec<(&str, &super::explain::Voice)> = order.iter().filter_map(|k| e.voices.get(*k).map(|v| (*k, v))).collect();
    for (i, (k, v)) in cast_list.iter().enumerate() {
        if i > 0 {
            voices.push(',');
        }
        voices.push_str(&format!("{}:{{\"n\":{},\"c\":{},\"i\":{i}}}", json_str(k), json_str(&v.name), json_str(&v.credit)));
    }
    voices.push('}');
    // 話す人（立ち絵か、名前の頭文字の丸）。1 人目は左、2 人目は右、3 人目からは左に並べる
    let mut left = String::new();
    let mut right = String::new();
    for (i, (k, v)) in cast_list.iter().enumerate() {
        let face = if v.image.is_empty() {
            format!("<span class=\"pl-ini\">{}</span>", esc(&v.name.chars().next().map(String::from).unwrap_or_default()))
        } else {
            format!("<img src=\"/img/{}/{}\" alt=\"\">", pct(&e.bundle), pct(k))
        };
        let cast = format!("<div class=\"pl-cast c{}\" data-w=\"{}\">{face}<div class=\"pl-nm\">{}</div></div>", i % 4, esc(k), esc(&v.name));
        if i == 1 { right.push_str(&cast) } else { left.push_str(&cast) }
    }
    let credits: Vec<String> = e.voices.iter().filter(|(k, _)| used.contains(k.as_str())).filter(|(_, v)| !v.credit.is_empty()).map(|(_, v)| esc(&v.credit)).collect();
    format!(
        "<div id=\"pl\" class=\"pl\"><div class=\"pl-row\"><div class=\"pl-side\">{left}</div><div id=\"pl-sub\" class=\"pl-sub\"><span id=\"pl-who\" class=\"pl-who\"></span><span id=\"pl-text\">「解説を聞く」を押すと、本文の場所を指しながら読み上げます。</span></div><div class=\"pl-side\">{right}</div></div>\
<div class=\"pl-ctl\"><button id=\"pl-start\" class=\"pl-main\">▶ 解説を聞く</button><button id=\"pl-prev\" title=\"前（←）\">◀</button><button id=\"pl-pause\" title=\"一時停止（Space）\">一時停止</button><button id=\"pl-next\" title=\"次（→）\">▶</button>\
<span id=\"pl-pos\" class=\"pl-pos\"></span><label class=\"pl-speed\">速さ <select id=\"pl-rate\"><option>0.8</option><option selected>1.0</option><option>1.2</option><option>1.4</option></select></label>\
<span class=\"pl-credit\">解説の文：AI が作成　音声：{}</span></div></div>\
<script>const STEPS={steps};const VOICES={voices};{JS}</script>",
        if credits.is_empty() { "なし（字幕のみ）".into() } else { credits.join(" / ") }
    )
}

const JS: &str = r#"
(function(){
let i=-1,playing=false,paused=false,timer=null;const au=new Audio();
const $=id=>document.getElementById(id);
function cast(w,v){document.querySelectorAll('.pl-cast').forEach(c=>c.classList.toggle('on',c.dataset.w===w));const sub=$('pl-sub');sub.className='pl-sub'+(v&&v.i!==undefined?' c'+(v.i%4):'');}
function clear(){document.querySelectorAll('.hl').forEach(e=>e.classList.remove('hl'));}
function show(k,now){const s=STEPS[k];clear();const el=document.getElementById(s.t);
 if(el){let p=el.parentElement;while(p){if(p.tagName==='DETAILS')p.open=true;p=p.parentElement;}
  el.classList.add('hl');const head=/^H[23]$/.test(el.tagName);el.scrollIntoView({behavior:now?'auto':'smooth',block:head?'start':'center'});}
 const v=VOICES[s.w]||{n:s.w};$('pl-who').textContent=v.n;cast(s.w,v);$('pl-text').textContent=s.x;$('pl-pos').textContent=(k+1)+' / '+STEPS.length;}
function next(){if(i+1<STEPS.length){go(i+1);}else{playing=false;$('pl-text').textContent='解説はここまでです。';$('pl-who').textContent='';clear();cast('',null);}}
function go(k){clearTimeout(timer);au.pause();i=k;show(k);if(!playing||paused)return;const s=STEPS[k];
 const rate=parseFloat($('pl-rate').value)||1;
 const fallback=()=>{timer=setTimeout(next,Math.max(2500,s.x.length*130)/rate);};
 if(s.a){au.src=s.a;au.playbackRate=rate;au.onended=()=>{timer=setTimeout(next,350);};au.onerror=fallback;au.play().catch(fallback);}else{fallback();}}
$('pl-start').onclick=()=>{playing=true;paused=false;go(i<0||i>=STEPS.length-1?0:i);};
$('pl-next').onclick=()=>{if(i+1<STEPS.length)go(i+1);};
$('pl-prev').onclick=()=>{if(i>0)go(i-1);};
$('pl-pause').onclick=()=>{if(!playing)return;paused=!paused;if(paused){clearTimeout(timer);au.pause();$('pl-pause').textContent='再開';}else{$('pl-pause').textContent='一時停止';go(i);}};
$('pl-rate').onchange=()=>{au.playbackRate=parseFloat($('pl-rate').value)||1;};
document.addEventListener('keydown',e=>{if(e.target.tagName==='SELECT')return;if(e.key==='ArrowRight'){$('pl-next').click();}else if(e.key==='ArrowLeft'){$('pl-prev').click();}else if(e.key===' '){e.preventDefault();if(!playing)$('pl-start').click();else $('pl-pause').click();}});
const m=location.hash.match(/^#step=(\d+)$/);if(m){const k=Math.min(STEPS.length,Math.max(1,+m[1]))-1;i=k;show(k,true);}
})();
"#;

const CSS: &str = r#"
:root{--bg:#fbfaf7;--fg:#1d1d1f;--mut:#5c5c66;--line:#d9d6cf;--card:#fff;--acc:#2f5d8a;--accbg:#e8eff7;--warn:#8a4b00;--warnbg:#fff3df;--ok:#1f6b3a;--okbg:#e6f4ea;--ex:#f1efea;--code:#f1efea;--hl:#ffd54a}
@media (prefers-color-scheme:dark){:root:not([data-theme="light"]){--bg:#17181b;--fg:#ececef;--mut:#a3a3ad;--line:#34353b;--card:#1f2024;--acc:#8fb8e6;--accbg:#22303f;--warn:#f0b45a;--warnbg:#3a2a12;--ok:#8fd4a5;--okbg:#18301f;--ex:#25262a;--code:#25262a;--hl:#c99a10}}
:root[data-theme="dark"]{--bg:#17181b;--fg:#ececef;--mut:#a3a3ad;--line:#34353b;--card:#1f2024;--acc:#8fb8e6;--accbg:#22303f;--warn:#f0b45a;--warnbg:#3a2a12;--ok:#8fd4a5;--okbg:#18301f;--ex:#25262a;--code:#25262a;--hl:#c99a10}
*{box-sizing:border-box}html{scroll-padding-top:16px}body.has-player{scroll-padding-bottom:190px}body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.7 "Noto Sans JP","Hiragino Sans","Yu Gothic UI",sans-serif}
body.has-player{padding-bottom:180px}
.layout{display:flex;max-width:1200px;margin:0 auto}
.toc{position:sticky;top:0;align-self:flex-start;width:220px;max-height:100vh;overflow:auto;padding:24px 8px 24px 16px;font-size:13px}
.toc .tt{font-weight:700;color:var(--mut);margin-bottom:4px}.toc ol{margin:0;padding-left:18px}.toc a{color:var(--fg);text-decoration:none}.toc a:hover{text-decoration:underline}
main{flex:1;min-width:0;max-width:940px;padding:24px 16px 48px}
@media (max-width:860px){.toc{display:none}}
h1{font-size:22px;margin:0 0 4px}h1 .sub{font-size:14px;font-weight:400;color:var(--mut);margin-left:10px}
h2{font-size:18px;margin:34px 0 8px;padding-bottom:4px;border-bottom:1px solid var(--line)}h3{font-size:15.5px;margin:20px 0 6px}
.idx td:nth-child(3),.idx th:nth-child(3){white-space:nowrap}.bmap{margin:8px 0 18px}.bmap svg{width:100%;max-width:680px;height:auto;display:block}.bmap .bt{font-size:15px;font-weight:600;fill:var(--fg)}.bmap .bs{font-size:12px;fill:var(--mut)}.bmap figcaption{font-size:13.5px;margin-top:6px}.bmap figcaption p{margin:0 0 4px}.bmap figcaption ul{margin:0;padding-left:1.3em}
.files{font-size:13px;color:var(--mut);margin:0}.lead2{color:var(--mut);font-size:13.5px;margin:2px 0 8px}
.exnote{background:var(--accbg);border-radius:6px;padding:6px 10px;font-size:13.5px}
[data-d=add]{background:#e6f4ea;box-shadow:inset 4px 0 0 #2e7d32}[data-d=chg]{background:#fff6dc;box-shadow:inset 4px 0 0 #e0a800}[data-d=old],[data-d=old] *{color:var(--mut);text-decoration:line-through}[data-d=old]{background:transparent}
.dbadge{display:inline-block;margin-left:8px;font-size:11.5px;font-weight:600;color:#8a6100;background:#fff6dc;border:1px solid #e0a800;border-radius:10px;padding:0 8px;vertical-align:middle}.dbadge.add{color:#1e5e22;background:#e6f4ea;border-color:#2e7d32}
.dsum{margin:4px 0 8px}.dgone{border:1px dashed #c0392b;border-radius:6px;padding:6px 10px;margin:8px 0}.dgl{font-size:12.5px;color:#c0392b;font-weight:600}.dgone [data-d=del],.dgone [data-d=del] *{text-decoration:line-through;color:var(--mut)}
.notice{background:var(--accbg);border-radius:6px;padding:8px 12px;font-size:13.5px;margin-bottom:12px}.notice ul{margin:4px 0 0;padding-left:20px}main.solo{max-width:1100px;margin:0 auto;padding:24px 16px}
code{background:var(--code);padding:1px 4px;border-radius:3px;font-size:12.5px}
.card{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:10px;margin:8px 0}
.scroll{overflow-x:auto}table{border-collapse:collapse;width:100%;font-size:13.5px;margin:6px 0}tbody td:first-child{min-width:8em}
th,td{border:1px solid var(--line);padding:5px 8px;text-align:left;vertical-align:top}th{background:var(--ex);font-weight:600}
table.kv{width:auto}table.kv th{white-space:nowrap}
.note{background:var(--accbg);border-left:3px solid var(--acc);padding:4px 10px;border-radius:4px;margin:4px 0;font-size:13.5px}
.inote{color:var(--mut);font-size:12.5px}.dim{color:var(--mut);font-size:12.5px}
.chg{background:var(--warnbg);color:var(--warn);border-radius:3px;padding:0 3px}

.go{font-size:12px;margin-left:4px}ol.checks{padding-left:22px}ol.checks li{margin:6px 0}ol.checks .adv{font-size:13px}ol.checks .tag{font-size:11.5px;color:var(--mut)}
details{margin:6px 0}summary{cursor:pointer;color:var(--acc)}pre{background:var(--code);padding:12px;border-radius:8px;overflow:auto;font-size:12.5px;line-height:1.5;white-space:pre-wrap;overflow-wrap:anywhere}
ul.items{list-style:none;margin:2px 0;padding-left:1em}ul.items li{margin:1px 0}.quote{border-left:3px solid var(--line);padding:2px 10px;margin:4px 0}
.tree{margin-left:14px;font-size:13px}.k{color:var(--acc)}.cm{color:var(--mut);font-style:italic}ol.tl{margin:0;padding-left:22px}
.fig{width:100%;height:auto;display:block}.fig text{fill:var(--fg);font-family:inherit}
.in{fill:var(--okbg);stroke:var(--ok);stroke-width:1.5}.ex{fill:var(--ex);stroke:var(--line)}.ctx{fill:var(--card);stroke:var(--acc);stroke-width:1.5}
.un{fill:var(--warnbg);stroke:var(--warn);stroke-dasharray:5 3}.lay{fill:var(--accbg)}.lay-no{fill:none;stroke:var(--line);stroke-dasharray:3 2}
.th{font-size:14px;font-weight:700}.tc{font-weight:600;text-anchor:middle}.tl{text-anchor:middle}.tm{font-size:12.5px}
.edge{stroke:var(--mut);stroke-width:1.4;stroke-dasharray:7 5;animation:edge-flow .9s linear infinite}
@keyframes edge-flow{to{stroke-dashoffset:-12}}@media (prefers-reduced-motion:reduce){.edge{animation:none}}.arh{fill:var(--mut)}.fig .el{font-size:11.5px;text-anchor:middle;fill:var(--mut);paint-order:stroke;stroke:var(--card);stroke-width:4px}.fig .tchg{text-anchor:middle;fill:var(--warn)}
.hl{outline:3px solid var(--hl);outline-offset:2px;background:color-mix(in srgb,var(--hl) 18%,transparent);transition:background .3s}
footer{margin-top:28px;font-size:12px;color:var(--mut)}
.pl{position:fixed;left:0;right:0;bottom:0;background:var(--card);border-top:1px solid var(--line);box-shadow:0 -4px 16px rgba(0,0,0,.08);padding:8px 16px;z-index:10}
.pl-row{max-width:1100px;margin:0 auto;display:flex;align-items:flex-end;gap:12px}.pl-side{display:flex;gap:8px;flex:0 0 auto;min-width:72px}
.pl-cast{width:72px;text-align:center;opacity:.35;transition:opacity .2s,transform .2s}.pl-cast.on{opacity:1;transform:translateY(-4px)}
.pl-cast img{width:72px;height:96px;object-fit:cover;object-position:top;display:block;margin:0 auto}
.pl-ini{display:flex;width:48px;height:48px;margin:0 auto;border-radius:50%;align-items:center;justify-content:center;color:#fff;font-weight:700;font-size:20px}
.pl-nm{font-size:11px;color:var(--mut);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.c0 .pl-ini{background:#2e7d32}.c1 .pl-ini{background:#8e3b8e}.c2 .pl-ini{background:#1565c0}.c3 .pl-ini{background:#c2185b}
.pl-sub{flex:1;font-size:16px;min-height:2.2em;border-left:4px solid var(--line);padding:4px 10px;border-radius:4px}.pl-who{font-weight:700;margin-right:8px}
.pl-sub.c0{border-color:#2e7d32}.pl-sub.c0 .pl-who{color:#2e7d32}.pl-sub.c1{border-color:#8e3b8e}.pl-sub.c1 .pl-who{color:#8e3b8e}.pl-sub.c2{border-color:#1565c0}.pl-sub.c2 .pl-who{color:#1565c0}.pl-sub.c3{border-color:#c2185b}.pl-sub.c3 .pl-who{color:#c2185b}
.pl-ctl{max-width:1100px;margin:4px auto 0;display:flex;gap:8px;align-items:center;flex-wrap:wrap;font-size:13px}
.pl button{font:inherit;border:1px solid var(--line);background:var(--bg);color:var(--fg);border-radius:6px;padding:3px 10px;cursor:pointer}
.pl .pl-main{background:var(--acc);color:var(--bg);border-color:var(--acc);font-weight:600}.pl-pos{color:var(--mut)}
.pl-speed select{font:inherit;background:var(--bg);color:var(--fg);border:1px solid var(--line);border-radius:4px}.pl-credit{margin-left:auto;color:var(--mut);font-size:12px}
"#;

// ---------------------------------------------------------------- sdh explain のサーバーが使うページ

/// 最初のページ（仕様の全体像）の表の 1 行。
pub struct IndexRow {
    pub bundle: String,
    /// 審査・承認の状態（「審査：有効」など）
    pub signoff: String,
    /// 解説の台本の状態（「あり」「古い」「なし」など）
    pub script: String,
    /// 台本に問題があるか
    pub script_bad: bool,
    /// 要チェック項目の数（その工程成果物の種類の規則がまだ無いときは None）
    pub checks: Option<usize>,
}

/// 工程成果物どうしの関係を示す、概念の図（厳密なベン図ではない。機能仕様・変更要求は 1 件ずつではなく代表の円）。
const BUNDLE_MAP: &str = r##"<figure class="bmap"><svg viewBox="0 0 680 300" role="img" aria-label="工程成果物どうしの重なり">
<rect x="4" y="4" width="672" height="292" rx="12" fill="var(--card)" stroke="var(--line)"/>
<text x="20" y="28" class="bt">仕様の全体</text>
<ellipse cx="250" cy="160" rx="215" ry="115" fill="var(--accbg)" stroke="var(--acc)" stroke-width="1.5"/>
<text x="250" y="72" text-anchor="middle" class="bt">戦術設計</text>
<text x="250" y="90" text-anchor="middle" class="bs">業務の区切りごとの規則</text>
<ellipse cx="135" cy="170" rx="75" ry="52" fill="var(--okbg)" stroke="var(--ok)" stroke-width="1.5"/>
<text x="135" y="158" text-anchor="middle" class="bt">視野</text>
<text x="135" y="176" text-anchor="middle" class="bs">検査するものと</text>
<text x="135" y="192" text-anchor="middle" class="bs">検査しないもの</text>
<ellipse cx="310" cy="160" rx="85" ry="50" fill="var(--warnbg)" stroke="var(--warn)" stroke-width="1.5"/>
<text x="310" y="158" text-anchor="middle" class="bt">戦略設計</text>
<text x="310" y="176" text-anchor="middle" class="bs">業務の区切り方と関係</text>
<ellipse cx="455" cy="215" rx="120" ry="50" fill="var(--hl)" fill-opacity=".22" stroke="var(--hl)" stroke-width="1.5"/>
<text x="505" y="212" text-anchor="middle" class="bt">機能仕様</text>
<text x="505" y="230" text-anchor="middle" class="bs">機能ごとの要求</text>
<ellipse cx="490" cy="95" rx="120" ry="48" fill="none" stroke="var(--mut)" stroke-width="1.5" stroke-dasharray="6 4"/>
<text x="520" y="90" text-anchor="middle" class="bt">変更要求</text>
<text x="520" y="108" text-anchor="middle" class="bs">稼働中の仕様を変える依頼</text>
</svg><figcaption><p>円が重なっている所は、両方の審査・承認の対象になります。</p><ul>
<li><b>戦術設計</b>の円は、視野と戦略設計を内側に含みます。戦術設計の承認では、視野と戦略設計も確認し直します。</li>
<li><b>機能仕様</b>の円は、機能 1 つにつき 1 つです（図には 1 つだけ描いています）。その機能が関わる戦略設計と戦術設計に重なります。承認は 2 回あります。書き終えたとき（機能仕様）と、実装してテストが通ったとき（実装と検証）です。</li>
<li><b>変更要求</b>の円（点線）は、変更 1 件につき 1 つです。変更する部分に重なるので、重なる場所は変更ごとに違います。</li>
</ul></figcaption></figure>"##;

/// 最初のページ（仕様の全体像）。重なりの図と、工程成果物ごとの行（全体解説と要チェック項目を、別のリンクで出す）。
/// まだ 1 件も無い種類（機能仕様など）も行を出し、図と表が食い違わないようにする。
pub fn index_page(rows: &[IndexRow]) -> String {
    let mut body = format!(
        "<h1>仕様の全体像</h1><p class=\"lead2\">仕様は、いくつかの部分に分けて、部分ごとに審査・承認します。この部分を「工程成果物」と呼びます。</p>{BUNDLE_MAP}\
<p class=\"lead2\">工程成果物ごとに、中身の説明（全体解説）と、審査・承認で人が決めること（要チェック項目）を開けます。</p>\
<div class=\"scroll\"><table class=\"idx\"><thead><tr><th>工程成果物</th><th>中身</th><th>審査・承認</th><th>全体解説</th><th>要チェック項目</th></tr></thead><tbody>"
    );
    for r in rows {
        let cls = if r.script_bad { " class=\"bad\"" } else { "" };
        let label = if r.bundle.starts_with("change:") { "変更の解説" } else { "全体解説" };
        let checks = match r.checks {
            Some(n) => format!("<a href=\"/c/{}\">要チェック項目</a>（{n} 件）", pct(&r.bundle)),
            None => "<span class=\"dim\">未対応</span>".to_string(),
        };
        body.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td{cls}><a href=\"/b/{}\">{label}</a>（台本：{}）</td><td>{checks}</td></tr>",
            esc(&bundle_name(&r.bundle)),
            esc(purpose(&r.bundle)),
            esc(&r.signoff),
            pct(&r.bundle),
            esc(&r.script)
        ));
    }
    for kind in ["feature", "verify", "change"] {
        if !rows.iter().any(|r| r.bundle.split(':').next() == Some(kind)) {
            body.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td colspan=\"3\"><span class=\"dim\">まだありません</span></td></tr>",
                esc(&bundle_name(kind)),
                esc(purpose(kind))
            ));
        }
    }
    body.push_str("</tbody></table></div>");
    solo_page("仕様の全体像", &body)
}

/// 要チェック項目のページ。sdh コマンドの規則が見つけた、審査・承認で人が決めること。各項目から、全体解説の本文の該当する場所へ移れる。
pub fn checks_page(v: &View) -> String {
    let _blocks = BlocksGuard::set(&v.files);
    let name = bundle_name(&v.bundle);
    let mut body = format!(
        "<h1>{}<span class=\"sub\">要チェック項目（{}のときに人が決めること）</span></h1><p class=\"lead2\">sdh コマンドの規則が見つけたものです。「本文で見る」を押すと、全体解説の本文の該当する場所へ移ります。</p>",
        esc(&name),
        signoff_word(&v.bundle)
    );
    if v.no_rules {
        body.push_str(&format!("<p>{}の要チェック項目を見つける規則は、まだありません。</p>", esc(&name)));
    } else if v.questions.is_empty() {
        body.push_str("<p>要チェック項目はありません。</p>");
    } else {
        body.push_str("<ol class=\"checks\">");
        for q in &v.questions {
            let mut extra = String::new();
            for (k, val) in &q.evidence {
                extra.push_str(&format!("<div class=\"tag\">{}：{}</div>", esc(k), marked_txt(val)));
            }
            if !q.items.is_empty() {
                extra.push_str("<ul>");
                for (item, why) in &q.items {
                    let why = if why.is_empty() { String::new() } else { format!("：{}", esc(why)) };
                    extra.push_str(&format!("<li>{}{why}</li>", marked(item)));
                }
                extra.push_str("</ul>");
            }
            body.push_str(&format!(
                "<li>{} <a class=\"go\" href=\"/b/{}#{}\">本文で見る</a>{extra}<div class=\"adv\">勧める案：{}</div><div class=\"tag\">規則 {}（{}）</div></li>",
                marked_txt(&q.title),
                pct(&v.bundle),
                esc(&q.target),
                marked(&q.advice),
                q.rule,
                q.kind
            ));
        }
        body.push_str("</ol>");
    }
    solo_page(&format!("{name} の要チェック項目"), &body)
}

/// 目次の無い 1 段のページ（一覧・要チェック項目）。
fn solo_page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><style>{CSS}td.bad{{color:var(--bad,#c0392b);font-weight:600}}</style></head><body><main class=\"solo\">{body}<footer>sdh explain</footer></main></body></html>\n",
        esc(title)
    )
}

/// ページの先頭（main の直後）に、知らせを差し込む。html は差し込む中身（エスケープ済み）。
pub fn with_notice(page: &str, html: &str) -> String {
    let notice = format!("<div class=\"notice\">{html}</div>");
    match page.find("<main").and_then(|i| page[i..].find('>').map(|j| i + j + 1)) {
        Some(at) => format!("{}{notice}{}", &page[..at], &page[at..]),
        None => page.to_string(),
    }
}

/// エスケープした文字（知らせを組み立てるため）。
pub fn escape(s: &str) -> String {
    esc(s)
}

/// URL のパスに入れる形にする。
pub fn pct(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b':' => o.push(b as char),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

#[cfg(test)]
mod basis_tests {
    use super::rationale_cell;
    use crate::spec::Basis;

    /// 根拠があれば理由の下に添え、無ければ今までどおり理由だけを出す。
    #[test]
    fn rationale_with_basis() {
        assert_eq!(rationale_cell("会計の決まり", &[]), "会計の決まり");
        assert_eq!(rationale_cell("", &[]), "―");
        let bs = vec![Basis { kind: "law".into(), r#ref: "消費税法 第 28 条".into() }, Basis { kind: "internal-rule".into(), r#ref: "経理規程 <3.2>".into() }];
        assert_eq!(rationale_cell("会計の決まり", &bs), "会計の決まり<div class=\"dim\">根拠　法令：消費税法 第 28 条、内部の規則：経理規程 &lt;3.2&gt;</div>");
    }
}

#[cfg(test)]
mod block_tests {
    use super::{BlocksGuard, block_lines, inline_notes, marked_txt, prose_html, txt};

    const Y: &str = "end_to_end:\n  - id: E2E-0001\n    statement: >-\n      次のときはエラーにする。\n      (1) 最上位。\n      (2) ホームそのもの。\n      それ以外は、ホストと同じになり、\n      コンテナの中の koya run は\n      checksums.txt を読む\n    tolerance: 0\n";

    /// `>-` で書いた値は、読み込んだ値（行を空白でつないだもの）から元の行を引ける。
    #[test]
    fn finds_original_lines() {
        let m = block_lines(Y);
        let key = "次のときはエラーにする。 (1) 最上位。 (2) ホームそのもの。 それ以外は、ホストと同じになり、 コンテナの中の koya run は checksums.txt を読む";
        assert_eq!(m.get(key).map(|v| v.len()), Some(6), "{m:?}");
    }

    /// 箇条書きの行は 1 項目ずつ並べ、文の途中で折り返した行は、日本語の間に空白を入れずにつなぐ。
    #[test]
    fn restores_items_and_joins_lines() {
        let ls: Vec<String> = block_lines(Y).into_values().next().unwrap();
        assert_eq!(
            prose_html(&ls),
            "<div class=\"ln\">次のときはエラーにする。</div><ul class=\"items\"><li>(1) 最上位。</li><li>(2) ホームそのもの。</li></ul><div class=\"ln\">それ以外は、ホストと同じになり、コンテナの中の koya run は checksums.txt を読む</div>"
        );
    }

    /// 描く間だけ引ける。1 行の値や、ファイルに無い値は、今までどおりエスケープだけする。
    #[test]
    fn txt_uses_blocks_only_while_rendering() {
        let key = "次のときはエラーにする。 (1) 最上位。 (2) ホームそのもの。 それ以外は、ホストと同じになり、 コンテナの中の koya run は checksums.txt を読む";
        {
            let _g = BlocksGuard::set(&[("spec/flows/FLOW-0001.yaml".to_string(), Y.to_string())]);
            assert!(txt(key).contains("<ul class=\"items\">"));
            assert_eq!(txt("a < b"), "a &lt; b");
            // 要チェック項目の文に引いた値は、「」を囲みに置き換える
            let q = marked_txt(&format!("約束 E2E-0001：「{key}」でよいですか。"));
            assert!(q.starts_with("約束 E2E-0001：<div class=\"quote\"><div class=\"ln\">次のときは") && q.ends_with("</div>でよいですか。"), "{q}");
        }
        assert_eq!(txt(key), super::esc(key));
    }

    /// 続けて書いたコメントの行は、1 つの補足にまとめる。
    #[test]
    fn notes_are_merged() {
        let ns = vec!["隔離環境が決めて渡し、".to_string(), "エンジンが引数に移す。".to_string(), "違いはエンジンに閉じる。".to_string()];
        assert_eq!(inline_notes(&ns), "<div class=\"inote\"><div class=\"ln\">※ 隔離環境が決めて渡し、エンジンが引数に移す。</div><div class=\"ln\">違いはエンジンに閉じる。</div></div>");
        assert_eq!(inline_notes(&[]), "");
    }
}

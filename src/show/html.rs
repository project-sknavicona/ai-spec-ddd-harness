//! 本文の HTML（sdh explain）。YAML の中身を、形式ごとの決まった図・表に起こす（1 ファイルで完結。ネットワークに出ない）。
//!
//! - 値は YAML に書かれたものだけを出す。言い換え・要約・推測はしない。
//! - 見出しや列の名前、閉じた語彙（02 の「閉じた語彙」）の意味は、sdh の形式の説明（docs/02）から取る。
//! - YAML のコメントは「補足：…」として、その要素の隣に出す（読む人に YAML を意識させないよう、出どころは書かない）。
//!   続けて書いた複数行のコメントは、1 つの補足にまとめる。
//! - `>` や `|` で複数行に書いた値は、元の行から箇条書きと改行を戻して出す（読み込んだ値では行が空白でつながるため）。
//! - 本文の要素には id を付ける。解説の台本と、要チェック項目のページが指す先になる。

use super::interact::{FIG_CSS, FIG_JS};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use super::explain::{Explain, json_str};
use super::{View, fingerprint, notes, parse_yaml};
use crate::spec::Spec;
use crate::yaml::{Kind, Node};

// ---------------------------------------------------------------- 文字の扱い

pub(super) fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// 文字の幅（em）。半角は 0.6、それ以外は 1。図の箱に収めるために使う。
fn text_em(s: &str) -> f64 {
    s.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum()
}

/// 幅 w（px）に収まる文字の大きさ（上限 max）。
pub(super) fn fit(s: &str, w: f64, max: f64) -> f64 {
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
                body.push(t.to_string());
            } else {
                break;
            }
            j += 1;
        }
        // 本文の字下げ（いちばん浅い行）だけを取る。リテラル（|）では、それより深い字下げは値の一部として残す（画面に出る文字などを、形のまま見せるため）
        let base = body.iter().filter(|x| !x.is_empty()).map(|x| x.len() - x.trim_start().len()).min().unwrap_or(0);
        let body: Vec<String> = body.into_iter().map(|x| if x.is_empty() { x } else if lit { x[base..].to_string() } else { x.trim_start().to_string() }).collect();
        let mut body = body;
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
    // 字下げした行（リテラルの中の、画面に出る文字やコマンドなど）は、形のまま囲みにする
    if lines.iter().any(|l| l.starts_with(' ')) {
        let mut o = String::new();
        let mut i = 0;
        while i < lines.len() {
            if lines[i].starts_with(' ') {
                let mut grp: Vec<&str> = vec![];
                while i < lines.len() && (lines[i].starts_with(' ') || (lines[i].is_empty() && lines.get(i + 1).is_some_and(|n| n.starts_with(' ')))) {
                    grp.push(&lines[i]);
                    i += 1;
                }
                let cut = grp.iter().filter(|x| !x.is_empty()).map(|x| x.len() - x.trim_start().len()).min().unwrap_or(0);
                let text = grp.iter().map(|x| if x.is_empty() { "" } else { &x[cut..] }).collect::<Vec<_>>().join("\n");
                o.push_str(&format!("<pre class=\"verb\">{}</pre>", esc(&text)));
            } else {
                let start = i;
                while i < lines.len() && !lines[i].starts_with(' ') {
                    i += 1;
                }
                o.push_str(&prose_html(&lines[start..i]));
            }
        }
        return o;
    }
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
        "telescope" => "sdh コマンドが構文を解析する（コード解析）",
        "visual" => "AI が読み、結果をファイルに残す（目視）",
        _ => by,
    }
}

pub(super) fn pattern_text(p: &str) -> &str {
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
        "" => "書いていない（まだ本番で動いていない）".into(),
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

/// ファイルの、列の i 番目の要素に付いた注記（要チェック項目の規則が、書いてある理由を根拠に添えるため）。
pub(super) fn item_notes_in(path: &str, text: &str, keys: &[&str], i: usize) -> Vec<String> {
    Src::new(path, text).item_notes(keys, i)
}

/// 流れの手順ごとの注記。手順の前に続くコメントと、手順の中の各行（context・via・produces）の行末のコメントを集める。
/// 流れの説明（図の再生・全文）で、手順が何をするかを仕様の書き手の言葉で示すため。
pub(super) fn flow_step_notes(s: &Spec, flow_id: &str) -> Vec<Vec<String>> {
    let Some(d) = s.flows.iter().find(|d| d.value.id == flow_id) else { return vec![] };
    step_notes_in(&d.path, &String::from_utf8_lossy(&d.bytes))
}

fn step_notes_in(path: &str, text: &str) -> Vec<Vec<String>> {
    step_notes(&Src::new(path, text))
}

fn step_notes(src: &Src) -> Vec<Vec<String>> {
    let Some(n) = &src.node else { return vec![] };
    let Some(seq) = at(n, &["steps"]) else { return vec![] };
    seq.content
        .iter()
        .map(|x| {
            let mut ns = super::notes(&src.lines, x.line);
            if x.kind == Kind::Map {
                for (k, _) in x.pairs() {
                    for c in super::notes(&src.lines, k.line) {
                        if !ns.contains(&c) {
                            ns.push(c);
                        }
                    }
                }
            }
            ns
        })
        .collect()
}

/// 関係の注記（context-map.yaml の relations の、その関係の前に続くコメントと行末のコメント）。
pub(super) fn relation_notes(s: &Spec, rel_id: &str) -> Vec<String> {
    let Some(d) = s.context_map.as_ref() else { return vec![] };
    let Some(i) = d.value.relations.iter().position(|r| r.id == rel_id) else { return vec![] };
    Src::new(&d.path, &String::from_utf8_lossy(&d.bytes)).item_notes(&["relations"], i)
}

/// 注記を 1 つの文にする（行をつなぐ）。読み上げと、図の説明の枠に使う。
pub(super) fn notes_text(ns: &[String]) -> String {
    let mut o = String::new();
    for l in ns.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        if o.chars().last().is_some_and(|c| c.is_ascii_alphanumeric()) && l.starts_with(|c: char| c.is_ascii_alphanumeric()) {
            o.push(' ');
        }
        o.push_str(l);
    }
    o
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

#[derive(Default)]
struct W {
    o: String,
    targets: Vec<(String, String)>,
    /// 目次（節の見出し）
    toc: Vec<(String, String)>,
    /// 今書いている節（h2 の id）
    cur_sec: String,
    /// 要素の id → その要素がある節（h2 の id）。目次に、解説のある節の印を付けるため
    sec_of: BTreeMap<String, String>,
    /// 多くの要素に共通の理由の書き出し（表では略す）
    common: Option<String>,
    /// 実装と検証のとき：受入基準 → 結果
    results: Option<BTreeMap<String, String>>,
    /// 実装と検証のとき：受領証（合格の根拠・テストのファイル・カバレッジ・静的解析）
    receipt: Option<crate::attest::Receipt>,
    /// 受領証が今のコミットのものでない（いちばん新しい受領証の結果を見せている）
    old_receipt: bool,
    /// リポジトリの根（テストのコードを読むため）
    root: std::path::PathBuf,
}

impl W {
    /// 要素に id を付け、解説が指せる場所として記録する。
    fn id(&mut self, id: &str, label: &str) -> String {
        if !self.targets.iter().any(|(t, _)| t == id) {
            self.targets.push((id.to_string(), label.to_string()));
            self.sec_of.insert(id.to_string(), self.cur_sec.clone());
        }
        format!(" id=\"{}\"", esc(id))
    }
    fn h2(&mut self, id: &str, title: &str) {
        self.cur_sec = id.to_string();
        let a = self.id(id, title);
        self.toc.push((id.to_string(), title.to_string()));
        self.o.push_str(&format!("<h2{a}>{}</h2>", esc(title)));
    }
    /// 理由の欄。多くの要素に共通の理由は［共通の理由］と略し、その要素だけの理由を目立たせる。
    fn rationale(&self, rationale: &str, basis: &[crate::spec::Basis]) -> String {
        let Some(c) = &self.common else { return rationale_cell(rationale, basis) };
        // 数え方（classify）と同じ判定で略す（表の印と、要判断事項の一覧の数が食い違わないように）
        let rest = match super::classify(rationale, Some(c)) {
            super::Why::Common => "",
            super::Why::CommonPlus(_) => rationale.trim()[c.len()..].trim_start_matches(['。', ' ', '\n']).trim(),
            _ => return rationale_cell(rationale, basis),
        };
        let tag = "<span class=\"cmn\" title=\"ページの先頭の「共通の理由」\">共通の理由</span>";
        let body = if rest.is_empty() { tag.to_string() } else { format!("{tag}<span class=\"dim\">補足：</span>{}", txt(rest)) };
        if basis.is_empty() { body } else { format!("{body}<div class=\"dim\">根拠　{}</div>", esc(&crate::spec::basis_text(basis))) }
    }
    /// 見出しと別の名前で、解説が指せる場所として記録する h3（リンクに添える名前を、中身が分かるものにする）。
    fn h3_labeled(&mut self, id: &str, title: &str, label: &str) {
        let a = self.id(id, label);
        self.o.push_str(&format!("<h3{a}>{}</h3>", esc(title)));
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
#[derive(Debug, Clone)]
pub struct Rendered {
    pub html: String,
    pub targets: Vec<(String, String)>,
    /// 基点と見比べたときの、足した・変えた・消した要素の数（見比べないときは None）
    pub changes: Option<(usize, usize, usize)>,
    /// 読む量（要判断事項と要約のページの本文の字数。詳細のページは 0）
    pub chars: usize,
}

/// 全体解説の最初のページ（要判断事項と要約。解説が読み上げるページ）。
pub fn page(s: &Spec, v: &View) -> String {
    render(s, v, None).html
}

/// 解説が指せる場所（要判断事項と要約のページの id と見出し）。
pub fn targets(s: &Spec, v: &View) -> Vec<(String, String)> {
    render(s, v, None).targets
}

/// 工程成果物の種類（feature:FEAT-0001 なら feature）。
fn kind_of(bundle: &str) -> &str {
    bundle.split(':').next().unwrap_or("")
}

/// 工程成果物の主役のファイル（model なら戦術設計、feature なら機能仕様）の置き場所の頭。
fn main_prefixes(kind: &str) -> &'static [&'static str] {
    match kind {
        "model" => &["spec/contexts/", "spec/laws.yaml", "spec/polestars.yaml"],
        "feature" | "verify" => &["spec/features/"],
        "change" => &["spec/changes/"],
        _ => &[],
    }
}

/// 詳細のページの区切り（鍵と見出し）。人が読み切れるよう、機能仕様は 1 つずつ、前の工程の再掲は別のページにする。
pub fn detail_parts(s: &Spec, v: &View) -> Vec<(String, String)> {
    let kind = kind_of(&v.bundle);
    let main = main_prefixes(kind);
    let has_prev = !main.is_empty() && v.files.iter().any(|(p, _)| !main.iter().any(|k| p.starts_with(k)));
    let prev_label = match kind {
        "model" => "前の工程の再掲（検査範囲と戦略設計）",
        _ => "前の工程の再掲（関わる流れと戦術設計）",
    };
    let mut out: Vec<(String, String)> = match kind {
        "model" => vec![("main".into(), "戦術設計".into())],
        "feature" | "verify" => s.features.iter().filter(|d| v.files.iter().any(|(p, _)| p == &d.path)).map(|d| (d.value.id.clone(), format!("機能仕様 {}：{}", d.value.id, d.value.title))).collect(),
        _ => return vec![("all".into(), "本文".into())],
    };
    if has_prev && matches!(kind, "model" | "feature" | "verify") {
        out.push(("prev".into(), prev_label.into()));
    }
    if kind == "verify" {
        out.push(("quality".into(), "品質の指標（合格の根拠・カバレッジ・静的解析）".into()));
    }
    out
}

/// 詳細のページの区切りに入るファイル。"*" はすべて（要判断事項の一覧の「前回から変わったもの」を求めるときに使う）。
fn part_files<'a>(s: &Spec, v: &'a View, part: &str) -> Vec<&'a (String, String)> {
    let main = main_prefixes(kind_of(&v.bundle));
    let is_main = |p: &str| main.iter().any(|k| p.starts_with(k));
    v.files
        .iter()
        .filter(|(p, _)| match part {
            "*" | "all" => true,
            "main" => is_main(p),
            "prev" => !is_main(p),
            id => s.features.iter().any(|d| &d.path == p && d.value.id == id),
        })
        .collect()
}

/// 本文の場所（id）が、どの詳細のページにあるか。
pub fn part_of(s: &Spec, v: &View, id: &str) -> String {
    let parts = detail_parts(s, v);
    let found = part_guess(s, v, id, &parts);
    // 無いコンテキストは返さない（リンクが行き先の無いページを指さないように）
    if parts.iter().any(|(k, _)| k == &found) { found } else { parts.first().map(|(k, _)| k.clone()).unwrap_or_else(|| "all".into()) }
}

fn part_guess(s: &Spec, v: &View, id: &str, parts: &[(String, String)]) -> String {
    if parts.len() == 1 {
        return parts[0].0.clone();
    }
    let prev_ids = ["field-", "sec-field", "cm-", "sec-cm", "rel-", "tr-", "term-", "sec-glossary", "flow-", "e2e-", "sec-e2e-", "feat-flows", "reprint"];
    match kind_of(&v.bundle) {
        "model" => if prev_ids.iter().any(|p| id.starts_with(p)) { "prev".into() } else { "main".into() },
        _ => {
            for d in &s.features {
                let f = &d.value;
                let own = id == format!("feat-{}", f.id)
                    || id == format!("why-{}", f.id)
                    || id == format!("sec-ac-other-{}", f.id)
                    || f.requirements.iter().any(|r| id == format!("req-{}", r.id))
                    || f.acceptance.iter().any(|a| id == format!("ac-{}", a.id));
                if own && parts.iter().any(|(k, _)| k == &f.id) {
                    return f.id.clone();
                }
            }
            "prev".into()
        }
    }
}

/// 詳細のページの場所（サーバーの URL）。
pub fn detail_href(bundle: &str, part: &str, id: &str) -> String {
    let hash = if id.is_empty() { String::new() } else { format!("#{}", esc(id)) };
    format!("/d/{}/{}{hash}", pct(bundle), pct(part))
}

/// タグを除いた文字の数（読む量の目安）。
pub fn text_len(html: &str) -> usize {
    // 畳んだ囲み（open の無い details）は、開かないと見えないので、見出し（summary）だけを数える
    let folded = regex::Regex::new(r"(?s)<details(?:\s[^>]*)?>\s*<summary[^>]*>(.*?)</summary>.*?</details>").expect("正規表現");
    let html = folded.replace_all(html, |c: &regex::Captures| if c[0].starts_with("<details open") || c[0][..c[0].find('>').unwrap_or(0)].contains(" open") { c[0].to_string() } else { c[1].to_string() });
    let re = regex::Regex::new(r"(?s)<(script|style|svg|title)\b.*?</(script|style|svg|title)>|<[^>]+>").expect("正規表現");
    let t = re.replace_all(&html, "");
    t.chars().filter(|c| !c.is_whitespace()).count()
}

/// 字数を読む時間にする（1 分に 500 字で見積もる）。
fn read_minutes(chars: usize) -> String {
    let m = (chars as f64 / 500.0).ceil().max(1.0) as usize;
    format!("約 {} 字（読むのに約 {m} 分）", fmt_n(chars))
}

fn fmt_n(n: usize) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    o
}

/// 要判断事項と要約のページ（全体解説の最初のページ。解説はこのページだけを指して読み上げる）。
/// 人が審査・承認のために読むのは、このページだけで済むようにする。工程成果物の全文は、詳細のページに分けて置く。
pub fn render(s: &Spec, v: &View, ex: Option<&Explain>) -> Rendered {
    let _blocks = BlocksGuard::set(&v.files);
    let kind = kind_of(&v.bundle).to_string();
    let common = super::common_rationale(super::bundle_rationales(s, &v.files).iter().map(String::as_str));
    let mut w = W { common: common.clone(), ..Default::default() };
    w.targets.push(("page-top".into(), "ページの先頭（要点）".into()));
    let how = signoff_word(&v.bundle);

    // 0. 要点（結論・工程の位置・主役の図・決めることの早見表・主な言葉の例え）。最初の画面で全体が分かるように
    let blocked: Vec<String> = {
        let mut v2 = vec![];
        let mut cur = crate::signoff::previous_bundle(&v.bundle);
        while !cur.is_empty() {
            if crate::signoff::evaluate(s, &cur, crate::cli::VERSION).status != crate::signoff::VALID {
                v2.push(bundle_name(&cur));
            }
            cur = crate::signoff::previous_bundle(&cur);
        }
        v2.reverse();
        v2
    };
    w.h2("sheet-point", "要点");
    w.p(&super::point::point(s, v, how, &kind, &blocked));
    w.p(POINT_END_MARK);

    // 決まっていること（全体像・図・要約）は概要に分けた。要判断事項の一覧は、決めないといけないことだけを書く。
    // 変更要求は、変更の中身そのものが決める対象なので、本文を要判断事項の一覧に載せる
    if kind == "change" {
        w.h2("sheet-summary", "変更要求の内容");
        summary(&mut w, s, v, &kind, common.as_deref(), false);
    }


    // 2. 決めること（要チェック項目）
    w.h2("sheet-decide", &format!("この{how}で決めること（{} 件）", v.questions.len()));
    w.p(&format!("<p class=\"lead2\">sdh コマンドの規則が見つけた、人が決めることです。項目ごとに、放っておくと何が起きるかと、確認の仕方を書いています。<b>答え方</b>：どれもこのままでよければ、{how}してよい。よくないものがあれば、{how}せずに、書いた人に直してもらう。詳しく見たいときだけ「詳細で見る」から開きます。</p>"));
    if v.no_rules {
        w.p("<p>この工程成果物の要チェック項目を見つける規則は、まだありません。</p>");
    } else if v.questions.is_empty() {
        w.p("<p>決めることはありません（規則に当てはまるものが無い）。</p>");
    } else {
        w.p("<ol class=\"checks nonum\">");
        let past = crate::signoff::load_resolutions(&s.root, &v.bundle).unwrap_or_default();
        for (i, q) in v.questions.iter().enumerate() {
            let before = past_resolutions(&past, q);
            let a = w.id(&format!("q-{}", i + 1), &format!("決めること {}：{}", i + 1, q.title.chars().take(40).collect::<String>()));
            // 要判断事項の一覧の中の場所（要約・検証の結果）は、このページの中へ。ほかは詳細のページへ
            // 検証の結果は要判断事項の一覧の中へ。全体像・要約にある場所は概要へ。ほかは全文（詳細）へ
            let on_sheet = q.target.starts_with("verify-");
            let in_design = ["sheet-", "sum-", "common-", "map-"].iter().any(|p| q.target.starts_with(p));
            let href = if on_sheet {
                format!("#{}", esc(&q.target))
            } else if in_design {
                format!("/s/{}#{}", pct(&v.bundle), esc(&design_anchor(&q.target)))
            } else {
                detail_href(&v.bundle, &part_of(s, v, &q.target), &q.target)
            };
            let go = if on_sheet { "このページの検証の結果で見る" } else if in_design { "概要で見る" } else { "全文で見る" };
            let c = super::point::cat(q);
            let cc = match c {
                super::point::Cat::Watch => "watch",
                super::point::Cat::Bulk => "bulk",
                super::point::Cat::Check => "check",
            };
            w.p(&format!("<li{a} class=\"qcard {cc}\"><div class=\"qhead\"><b class=\"qn\">決めること {}</b>{}</div><div class=\"qq\">{}</div><a class=\"go\" href=\"{href}\">{go}</a>{before}{}</li>", i + 1, super::point::cat_badge(c), marked_txt(&q.title), question_body(q, how, false)));
        }
        w.p("</ol>");
    }
    // 3. 前回から変わったもの（render_with_base が、ここに差し込む）
    w.p(CHANGES_MARK);

    // 4. 実装と検証：検証の結果
    if let Some(vi) = &v.verify {
        verify_section(&mut w, s, v, vi);
    }

    // 5. 概要への入口（決まっていることは概要に書く。要判断事項の一覧には載せない）
    let detail_total: usize = detail_parts(s, v).iter().map(|(k, _)| text_len(&render_detail(s, v, k).html)).sum();
    if kind != "change" {
        w.p(&format!("<p class=\"design-go\"><a href=\"/s/{}\">この工程の概要（決まっていること）を開く</a></p>", pct(&v.bundle)));
    }

    let mut body = w.o.clone();
    // このページの用語
    // 要判断事項の一覧には言葉の一覧を載せない（言葉の意味は、下線の付いた語にマウスを載せると出る）
    let terms = String::new();
    body = mark_terms(&body, &adr_titles(s), &term_notes(s));
    body = link_ids(&body, &w.targets);
    body = glue_numbers(&body);
    let toc: String = w.toc.iter().map(|(id, l)| format!("<li><a href=\"#{}\">{}</a></li>", esc(id), esc(l))).collect();
    let b = esc(&bundle_name(&v.bundle));
    let no = esc(&with_no(&bundle_name(&v.bundle)));
    let player = ex.map(player).unwrap_or_default();
    // 解説の案内は、要判断事項の一覧の手順の畳み（伝え方の型と、解説について）にまとめた
    let ex_note = "";
    // 字数は、ページに見える文字の全部（目次や知らせも含む）で数える（後で差し込む）
    let amount = format!("<p class=\"amount\">このページ：{AMOUNT_MARK}。詳細（全文）は全部で{}。</p>", read_minutes(detail_total));
    // 前の工程の状態と、記録のしかた（何を済ませてから、どのコマンドで記録するか）
    let prev = crate::signoff::previous_bundle(&v.bundle);
    let mut steps = String::new();
    // 有効でない前の工程を、いちばん前のものからすべて挙げる（直前だけを書くと、その前も済んでいないことが分からないため）
    let mut chain: Vec<String> = vec![];
    let mut cur = prev.clone();
    while !cur.is_empty() {
        if crate::signoff::evaluate(s, &cur, crate::cli::VERSION).status != crate::signoff::VALID {
            chain.push(cur.clone());
        }
        cur = crate::signoff::previous_bundle(&cur);
    }
    chain.reverse();
    if chain.len() > 1 {
        let list: Vec<String> = chain
            .iter()
            .map(|b| {
                let ps = crate::signoff::evaluate(s, b, crate::cli::VERSION);
                format!("<a href=\"/b/{}\">{}</a>（<code>sdh {} {}</code>）", pct(b), esc(&bundle_name(b)), if ps.kind == crate::signoff::KIND_EXAMINATION { "examine" } else { "approve" }, esc(b))
            })
            .collect();
        steps.push_str(&format!("<li>先に、前の工程を順に済ませます（どれもまだ有効でない）：{}。この{how}は、それらが有効になってからできます。</li>", list.join(" → ")));
        chain.clear();
    }
    for prev in &chain {
        let prev = prev.clone();
        let ps = crate::signoff::evaluate(s, &prev, crate::cli::VERSION);
        {
            steps.push_str(&format!(
                "<li>先に、前の工程（{}）の{}を済ませます（今は{}。<a href=\"/b/{}\">その要判断事項の一覧</a>を読み、端末で <code>sdh {} {}</code>）。この{how}は、前の工程が有効になってからできます。</li>",
                esc(&bundle_name(&prev)),
                crate::signoff::kind_text(&ps.kind),
                if ps.status == crate::signoff::STALE { "失効" } else { "まだ記録が無い" },
                pct(&prev),
                if ps.kind == crate::signoff::KIND_EXAMINATION { "examine" } else { "approve" },
                esc(&prev)
            ));
        }
    }
    let cmd = if how == "審査" { "examine" } else { "approve" };
    if !prev.is_empty() && !v.bundle.starts_with("change:") {
        steps.push_str(&format!(
            "<li>この{how}の記録には、前の工程（{}まで）の今の内容も一緒に入ります（前の工程が変わったら、この記録も失効させるため）。前の工程の内容は、それぞれの審査・承認で確認したものとして扱います。ここで読み直す必要はなく、あなたが引き受けるのは、このページの「決めること」です。</li>",
            esc(&bundle_name(&prev))
        ));
    }
    if crate::signoff::active_delegation(s).is_some() {
        steps.push_str("<li>今は、審査・承認を AI の合議に任せています（<code>sdh delegate</code>）。合議で過半数が賛成すれば記録されるので、人が打つコマンドはありません。人が自分で確認したいときは、次のとおりにします。</li>");
    }
    steps.push_str(&format!(
        "<li>このページの「決めること」を読んで決めます。よければ、端末で <code>sdh {cmd} {}</code> を打って記録します（AI のセッションの中では打てません）。よくなければ記録せず、直してほしい所を、項目の番号を添えて書いた人に伝えます。<details class=\"how2\"><summary>伝え方の型と、解説について</summary>伝える先は、書いた人（仕様を AI に書かせているなら、その AI のセッション）。型：「決めること 2：直してほしい（何を）」「決めること 3：質問（何を）」「決めること 1：よいが気になる（何が）」「決めること 4：保留（何があれば決められるか）」。下の「解説を聞く」は、AI が作った解説を、このページの場所を指しながら読み上げるもので、理解の助けです。判断の対象は本文です。</details></li>",
        esc(&v.bundle)
    ));
    let steps = format!("<details class=\"howbox\"><summary>記録のしかた（前の工程・コマンド・伝え方）</summary><ol class=\"howto\">{steps}</ol></details>");
    let html = format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>{no}要判断事項の一覧</title><style>{CSS}{FIG_CSS}</style></head><body{}><div class=\"layout\"><nav class=\"toc\"><div class=\"tt\">目次</div><ol>{toc}</ol></nav><main>{}\
<h1 id=\"page-top\">{b}<span class=\"sub\">{}（{how}）</span></h1>{amount}{body}\
<footer>sdh が YAML と記録から機械的に作成。表示のハッシュ値 {}</footer></main></div>{player}<script>{OPEN_JS}{FIG_JS}</script></body></html>\n",
        if ex.is_some() { " class=\"has-player\"" } else { "" },
        gnav(&v.bundle, Here::Sheet),
        purpose(&v.bundle),
        fingerprint(v)
    );
    // 記録のしかたと言葉の一覧は、要点（結論と図）の後ろに置く（結論を先に）
    let html = html.replacen(POINT_END_MARK, &format!("{steps}{ex_note}{terms}"), 1);
    let chars = text_len(&html.replace(AMOUNT_MARK, "約 00,000 字（読むのに約 00 分）"));
    let html = html.replace(AMOUNT_MARK, &read_minutes(chars));
    Rendered { html, targets: w.targets, changes: None, chars }
}

/// 要点の終わりの印（記録のしかたと言葉の一覧を、ここに差し込む）。
const POINT_END_MARK: &str = "<!--sdh-point-end-->";

/// 数字と、前後の日本語のあいだの半角空白を、折り返さない空白にする（「1 / つずつ」「要求 / 34 件」のような、数と単位の間の改行を防ぐ）。
/// タグの中と、script・style・pre・code の中は変えない。
fn glue_numbers(html: &str) -> String {
    let tag = regex::Regex::new(r"(?s)<(script|style|pre|code)\b.*?</(script|style|pre|code)>|<[^>]+>").expect("正規表現");
    let after = regex::Regex::new(r"([0-9０-９]) ([^\x00-\x7F])").expect("正規表現");
    let before = regex::Regex::new(r"([^\x00-\x7F]) ([0-9０-９])").expect("正規表現");
    let mut out = String::with_capacity(html.len());
    let mut last = 0;
    for m in tag.find_iter(html) {
        let t = &html[last..m.start()];
        let t = after.replace_all(t, "$1\u{00A0}$2");
        let t = before.replace_all(&t, "$1\u{00A0}$2");
        out.push_str(&t);
        out.push_str(m.as_str());
        last = m.end();
    }
    out.push_str(&html[last..]);
    out
}

/// 概要（決まっていること）のページ。全体像の図・主な言葉の例え・要約と、全文への入口。
/// 決めないといけないこと（要判断事項の一覧）は載せない（設計資料と課題の一覧を 1 つの資料に混ぜない）。
pub fn render_design(s: &Spec, v: &View) -> String {
    let _blocks = BlocksGuard::set(&v.files);
    let kind = kind_of(&v.bundle).to_string();
    let common = super::common_rationale(super::bundle_rationales(s, &v.files).iter().map(String::as_str));
    let mut w = W { common: common.clone(), ..Default::default() };
    // 何のためのシステムかを、どの概要でも最初に置く（設計の判断の拠りどころ）
    w.p(&why_box(s, false));
    w.h2("design-point", "全体の形（図）");
    w.p(&super::point::design_head(s, v, &kind));
    w.h2("sheet-summary", "全体像（要約）");
    summary(&mut w, s, v, &kind, common.as_deref(), true);
    w.h2("design-full", "全文");
    let mut rows = String::new();
    for (k, label) in detail_parts(s, v) {
        let n = text_len(&render_detail(s, v, &k).html);
        rows.push_str(&format!("<li><a href=\"{}\">{}</a>　<span class=\"dim\">{}</span></li>", detail_href(&v.bundle, &k, ""), esc(&label), read_minutes(n)));
    }
    rows.push_str(&format!("<li><a href=\"/r/{}\">原文（YAML のファイル {} 件）</a></li>", pct(&v.bundle), v.files.len()));
    w.p(&format!("<ul class=\"parts\">{rows}</ul>"));
    let mut body = w.o.clone();
    let terms = terms_box(&body);
    body = mark_terms(&body, &adr_titles(s), &term_notes(s));
    body = link_ids(&body, &w.targets);
    body = glue_numbers(&body);
    // 概要では、要約の表は中身そのものなので開いておく
    body = body.replace("<details class=\"tbl\">", "<details class=\"tbl\" open>").replace("<details class=\"map\">", "<details class=\"map\" open>");
    let toc: String = w.toc.iter().map(|(id, l)| format!("<li><a href=\"#{}\">{}</a></li>", esc(id), esc(l))).collect();
    let b = esc(&bundle_name(&v.bundle));
    let no = esc(&with_no(&bundle_name(&v.bundle)));
    let gnav = gnav(&v.bundle, Here::Design);
    format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>{no}概要</title><style>{CSS}{FIG_CSS}</style></head><body><div class=\"layout\"><nav class=\"toc\"><div class=\"tt\">目次</div><ol>{toc}</ol></nav><main>\
{gnav}\
<h1 id=\"page-top\">{b}<span class=\"sub\">概要（{}）</span></h1><p class=\"lead2\">この工程成果物で<b>決まっていること</b>です。審査・承認で<b>決めないといけないこと</b>は、別の資料（要判断事項の一覧）にあります。</p>{terms}{body}\
<footer>sdh が YAML から機械的に作成</footer></main></div><script>{OPEN_JS}{FIG_JS}</script></body></html>\n",
        purpose(&v.bundle)
    )
}

/// 要判断事項の一覧で、決めることの一覧を畳まずに出す字数の上限。
const ITEMS_OPEN_MAX: usize = 400;
/// この件数までの一覧は、判断の材料そのものなので畳まない（各項目の長い説明だけを畳む）。
const ITEMS_OPEN_COUNT: usize = 10;
/// 項目の説明がこの字数を超えたら、項目ごとに畳む。
const WHY_OPEN_MAX: usize = 160;

/// 要判断事項の一覧の字数を、ページを組み立てた後に差し込む場所。
const AMOUNT_MARK: &str = "\u{1}AMOUNT\u{1}";

/// 要判断事項の一覧の「前回から変わったもの」を差し込む場所。
pub(super) const CHANGES_MARK: &str = "<!--sdh:changes-->";

/// 要チェック項目の、放っておくと何が起きるか・根拠・一覧・答え方（要判断事項の一覧と要チェック項目のページで共通）。
/// 規則の名前と P7 の種類は、読む人の判断に要らないので、目立たせない（要チェック項目のページの末尾にだけ出す）。
fn question_body(q: &super::Question, how: &str, with_rule: bool) -> String {
    let mut o = String::new();
    let imp = super::impact(q.rule);
    if !imp.is_empty() {
        o.push_str(&format!("<div class=\"imp\">放っておくと：{}</div>", esc(imp)));
    }
    o.push_str(&super::point::security_chain(q));
    for (k, val) in &q.evidence {
        o.push_str(&format!("<div class=\"tag\">{}：{}</div>", esc(k), marked_txt(val)));
    }
    // 確かめ方は一覧より前に出す（畳みを開くかを決める前に、何をどう読むかが分かるように）
    let sents = sentences(&q.advice);
    if sents.len() >= 3 {
        let li: String = sents.iter().map(|x| format!("<li>{}</li>", marked(x))).collect();
        o.push_str(&format!("<div class=\"adv\">確認の仕方・直し方：<ul>{li}</ul></div>"));
    } else {
        o.push_str(&format!("<div class=\"adv\">確認の仕方・直し方：{}</div>", marked(&q.advice)));
    }
    // 件数の少ない一覧（判断の材料そのもの）は畳まずに見せ、各項目の長い説明だけを項目ごとに畳む
    if !q.items.is_empty() && q.items.len() <= ITEMS_OPEN_COUNT {
        let mut list = String::from("<ul>");
        for (item, why) in &q.items {
            let why = if why.is_empty() {
                String::new()
            } else if why.chars().count() > WHY_OPEN_MAX {
                format!("<details class=\"why\"><summary>{}（続きを開く・約 {} 字）</summary><div class=\"why\">{}</div></details>", marked_txt(&super::head_of(why, 60)), fmt_n(why.chars().filter(|c| !c.is_whitespace()).count()), marked_txt(why))
            } else {
                format!("<div class=\"why\">{}</div>", marked_txt(why))
            };
            list.push_str(&format!("<li>{}{why}</li>", marked_txt(item)));
        }
        list.push_str("</ul>");
        o.push_str(&list);
    } else if !q.items.is_empty() {
        let mut list = String::from("<ul>");
        for (item, why) in &q.items {
            let why = if why.is_empty() { String::new() } else { format!("<div class=\"why\">{}</div>", marked_txt(why)) };
            list.push_str(&format!("<li>{}{why}</li>", marked_txt(item)));
        }
        list.push_str("</ul>");
        // 長い一覧は畳む（開くかどうかを、件数と字数を見て、読む人が決められるように）
        let n = text_len(&list);
        if n > ITEMS_OPEN_MAX {
            // 畳む前に、何が入っているか（ID）を見せる。件数が多いときは先頭だけ
            let ids: Vec<String> = q
                .items
                .iter()
                .map(|(x, _)| {
                    let x = x.trim_start_matches("【補足に別の決定】");
                    x.split(['（', '　', '：', '【', ' ']).next().unwrap_or(x).to_string()
                })
                .collect();
            if q.items.iter().all(|(x, _)| x.starts_with('「')) {
                // 言葉の一覧は、題名の下の「言葉」の行に名前が出ているので、ここでは繰り返さない
            } else if q.items.len() <= 5 {
                // 件数が少なければ、何の要素かが分かるように、書き出しも添える
                let heads: Vec<String> = q
                    .items
                    .iter()
                    .map(|(x, why)| {
                        let x = x.trim_start_matches("【補足に別の決定】");
                        // 項目が ID だけのときは、説明の書き出しを添える
                        if x.chars().count() < 30 && !why.is_empty() { format!("{x}　{}", super::head_of(why, 60)) } else { super::head_of(x, 120) }
                    })
                    .collect();
                o.push_str(&format!("<div class=\"tag\">一覧の内容：<br>{}</div>", heads.iter().map(|h| esc(h)).collect::<Vec<_>>().join("<br>")));
            } else if q.items.len() <= 12 {
                o.push_str(&format!("<div class=\"tag\">一覧の内容：{}</div>", esc(&ids.join("・"))));
            }
            o.push_str(&format!("<details class=\"items\"><summary>一覧（{} 件・約 {} 字）を開く</summary>{list}</details>", q.items.len(), fmt_n(n)));
        } else {
            o.push_str(&list);
        }
    }
    let _ = how;
    if !q.links.is_empty() {
        let ls: Vec<String> = q.links.iter().map(|(l, h)| format!("<a href=\"{}\">{}</a>", esc(h), esc(l))).collect();
        o.push_str(&format!("<div class=\"tag\">判断の材料：{}</div>", ls.join("　")));
    }
    if with_rule {
        o.push_str(&format!("<div class=\"tag\">見つけた規則 {}（{}）</div>", q.rule, esc(super::kind_label(q.kind))));
    }
    o
}

/// 文に分ける（「。」で。括弧の中の「。」では分けない）。
fn sentences(t: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut depth = 0i32;
    for c in t.chars() {
        cur.push(c);
        match c {
            '（' | '(' | '「' => depth += 1,
            '）' | ')' | '」' => depth -= 1,
            '。' if depth <= 0 => out.push(std::mem::take(&mut cur)),
            _ => {}
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// ページの字数（畳みも全部開いたとき）。
pub fn text_len_all(html: &str) -> usize {
    let re = regex::Regex::new(r"(?s)<(script|style|svg|title)\b.*?</(script|style|svg|title)>|<[^>]+>").expect("正規表現");
    re.replace_all(html, "").chars().filter(|c| !c.is_whitespace()).count()
}

/// 目視の記録の「何を」を、人が読む言葉にする（英語の軸と述語のままでは意味が取れないため）。
fn visual_what(axis: &str, pred: &str) -> String {
    let a = match axis {
        "effect" => "働き",
        "dependency" => "依存",
        "contract" => "約束",
        "structure" => "作り",
        "data" => "データ",
        _ => axis,
    };
    let p = match pred {
        "calls" => "呼ぶ",
        "depends_on" => "依存する",
        "requires" => "求める",
        "provides" => "用意する",
        "reads" => "読む",
        "writes" => "書く",
        "sets" => "設定する",
        "runs" => "動かす",
        "copies" => "コピーする",
        "installs" => "入れる",
        _ => pred,
    };
    format!("{a}：{p}（{axis} {pred}）")
}

/// 言葉の注の 1 つの意味の長さの上限（字）。
const NOTE_MAX: usize = 60;

/// 要判断事項の一覧から概要の場所を指すときの、ページの中の行き先。概要に表を置かない要素は、図の中の要素（#k=キー）を指す。
fn design_anchor(t: &str) -> String {
    if let Some(r) = t.strip_prefix("sum-REL-") {
        return format!("k=rel:REL-{r}");
    }
    if let Some(r) = t.strip_prefix("sum-FLOW-") {
        return format!("k=flow:FLOW-{r}");
    }
    if let Some(r) = t.strip_prefix("sum-FEAT-").or_else(|| t.strip_prefix("map-FEAT-")) {
        return format!("k=feat:FEAT-{r}");
    }
    if t == "sheet-relations" || t == "sheet-map" {
        return "design-point".into();
    }
    if let Some(c) = t.strip_prefix("sum-")
        && !c.contains('-')
    {
        return format!("k=ctx:{c}");
    }
    t.to_string()
}

/// 要約。工程成果物の中身を、件数と、個別に決めたものの数で 1 表にまとめる。
/// design（概要）では、図と同じ中身を繰り返す表（関係・流れ・コンテキスト・機能ごとの件数、機能とコンテキストの対応表）は出さない。
/// その中身は、図にマウスを載せると図の横に出る（図と表を行き来させない）。
fn summary(w: &mut W, s: &Spec, v: &View, kind: &str, common: Option<&str>, design: bool) {
    // 共通の理由と違う理由で決めた要素の数（要判断事項の一覧の「決めること」で、1 件ずつ問うもの）
    let individual = |r: &str| super::classify(r, common) == super::Why::Other;
    let has = |p: &str| v.files.iter().any(|(f, _)| f == p);
    // 実装と検証では、共通の理由は機能仕様の要判断事項の一覧で見たものなので、繰り返さない
    if common.is_some() && kind != "field" && kind != "verify" {
        w.p("<p class=\"lead2\">表の「違う理由」は、多くの要素に共通の理由（下の囲み）と違う理由で決めた要素の数です。</p>");
    }
    match kind {
        "feature" | "verify" => {
            let results = v.verify.as_ref().and_then(|vi| vi.receipt.as_ref()).map(|r| &r.results);
            let mut cols = vec!["機能仕様", "要求", "受入基準", "違う理由"];
            if results.is_some() {
                cols.push("テスト合格");
            }
            // 実装と検証で、どの機能も全部合格なら、表は機能仕様の承認で見たものと同じなので畳む（合格でない機能があれば開いて出す）
            let feats: Vec<_> = s.features.iter().filter(|d| has(&d.path)).collect();
            let all_pass = results.is_some_and(|rs| feats.iter().all(|d| d.value.acceptance.iter().all(|a| rs.get(&a.id).map(String::as_str) == Some("pass"))));
            let fold = kind == "verify" && all_pass && feats.iter().any(|d| !d.value.acceptance.is_empty());
            if fold {
                w.p(&format!("<p>{} 件の機能仕様の受入基準は、すべて合格です。機能ごとの表（機能仕様の要約と同じ表に、合格の数を追加したもの）は畳んであります。</p><details><summary>機能仕様ごとの合否（{} 件）を開く</summary>", feats.len(), feats.len()));
            }
            // 機能仕様では、要点の濃淡図で同じ機能を見ているので、件数の表は畳む
            if kind == "feature" && !design {
                w.p("<details class=\"tbl\"><summary>機能ごとの件数（要求・受入基準・違う理由）を表で見る</summary>");
            }
            let skip_tbl = kind == "feature" && design;
            if skip_tbl {
                // 機能ごとの目的（何のための機能か）。図には収まらない、機能の存在理由を言葉で並べる
                let mut fs: Vec<_> = s.features.iter().filter(|d| has(&d.path)).collect();
                fs.sort_by(|a, b| a.value.id.cmp(&b.value.id));
                let missing = fs.iter().filter(|d| d.value.purpose.trim().is_empty()).count();
                let li: String = fs
                    .iter()
                    .map(|d| {
                        let f = &d.value;
                        let p = if f.purpose.trim().is_empty() { "<span class=\"whymiss\">目的が書かれていません</span>".to_string() } else { txt(&f.purpose) };
                        format!("<li id=\"purpose-{}\"><span class=\"fpt\"><a href=\"{}\">{}</a> {}</span><div class=\"fpp\">{p}</div></li>", esc(&f.id), detail_href(&v.bundle, &f.id, ""), esc(&f.id), esc(&f.title))
                    })
                    .collect();
                w.h3("sheet-purposes", "機能ごとの目的（何のための機能か）");
                if missing > 0 {
                    w.p(&format!("<p class=\"whymiss\">{} 件中 {missing} 件の機能に、目的が書かれていません。</p>", fs.len()));
                }
                w.p(&format!("<ul class=\"fpl\">{li}</ul>"));
                w.p("<p class=\"lead2\">機能ごとの要求の数と、どのコンテキストに関わるかは、上の図（ユースケース図と濃淡図）にマウスを載せると、図の横に出ます。</p>");
            }
            let save = w.o.len();
            w.table_head(&cols);
            for d in s.features.iter().filter(|d| has(&d.path)) {
                let f = &d.value;
                let ind = f.requirements.iter().filter(|r| individual(&r.rationale)).count();
                let mut cells = vec![
                    format!("<a href=\"{}\">{}</a> {}", detail_href(&v.bundle, &f.id, ""), esc(&f.id), esc(&f.title)),
                    f.requirements.len().to_string(),
                    f.acceptance.len().to_string(),
                    if ind == 0 { "0".into() } else { format!("<b>{ind}</b>") },
                ];
                if let Some(rs) = results {
                    let ok = f.acceptance.iter().filter(|a| rs.get(&a.id).map(String::as_str) == Some("pass")).count();
                    cells.push(format!("{ok} / {}", f.acceptance.len()));
                }
                w.tr(&format!("sum-{}", f.id), &format!("要約 {}：{}", f.id, f.title), &cells);
            }
            w.table_end();
            if skip_tbl {
                w.o.truncate(save);
            }
            if kind == "feature" && !design {
                w.p("</details>");
            }
            if fold {
                w.p("</details>");
            }
            // 機能とコンテキストの対応（全体図）。どの機能が、どのコンテキストの規則に関わるかを、要求の数で示す
            let ctxs: Vec<String> = s.context_map.as_ref().map(|d| d.value.contexts.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
            // いちばん大きい機能（全体の中心の目安）
            if let Some(big) = s.features.iter().filter(|d| has(&d.path)).max_by_key(|d| d.value.requirements.len()) {
                w.p(&format!("<p class=\"lead2\">要求がいちばん多いのは {} {}（要求 {} 件）です。</p>", esc(&big.value.id), esc(&big.value.title), big.value.requirements.len()));
            }
            // 実装と検証では、対応の表は機能仕様の承認で見たものなので出さない
            if !ctxs.is_empty() && kind == "feature" && !design {
                // 機能とコンテキストの対応の表
                w.h3("sheet-map", "機能とコンテキストの対応（要求の数）");
                w.p("<details class=\"map\"><summary>表を開く（どの機能が、どのコンテキストの規則で動くかの対応表）</summary><p class=\"lead2\">行が機能仕様、列がコンテキストです。数は、そのコンテキストに関わる要求の数です。</p>");
                let mut cols = vec!["機能仕様".to_string()];
                cols.extend(ctxs.iter().map(|c| super::ctx_label(s, c)));
                let col_refs: Vec<&str> = cols.iter().map(String::as_str).collect();
                w.table_head(&col_refs);
                for d in s.features.iter().filter(|d| has(&d.path)) {
                    let f = &d.value;
                    let mut cells = vec![format!("{} {}", esc(&f.id), esc(&super::head_of(&f.title, 24)))];
                    for c in &ctxs {
                        let n = f.requirements.iter().filter(|r| r.touches.as_ref().is_some_and(|t| &t.context == c)).count();
                        cells.push(if n == 0 { "<span class=\"dim\">―</span>".into() } else { n.to_string() });
                    }
                    w.tr(&format!("map-{}", f.id), &format!("対応 {}", f.id), &cells);
                }
                w.table_end();
                w.p("</details>");
            }
        }
        "model" => {
            let save = w.o.len();
            w.p("<details class=\"tbl\"><summary>コンテキストごとの件数を表で見る（要点のカードと同じ内容）</summary>");
            w.table_head(&["コンテキスト", "集約（業務のまとまり）", "不変条件", "方針", "違う理由"]);
            for d in s.models.iter().filter(|d| has(&d.path)) {
                let m = &d.value;
                let invs: Vec<&crate::spec::Invariant> = m.aggregates.iter().flat_map(|a| a.invariants.iter()).collect();
                let ind = invs.iter().filter(|i| individual(&i.rationale)).count() + m.policies.iter().filter(|p| individual(&p.rationale)).count();
                let href = detail_href(&v.bundle, "main", &format!("model-{}", m.context));
                w.tr(
                    &format!("sum-{}", m.context),
                    &format!("要約 コンテキスト {}", super::ctx_label(s, &m.context)),
                    &[format!("<a href=\"{href}\">{}</a>", esc(&super::ctx_label(s, &m.context))), if m.aggregates.is_empty() { "―".into() } else { m.aggregates.iter().map(|a| term_of(s, &a.name)).collect::<Vec<_>>().join("・") }, invs.len().to_string(), m.policies.len().to_string(), if ind == 0 { "0".into() } else { format!("<b>{ind}</b>") }],
                );
            }
            w.table_end();
            w.p("</details>");
            if design {
                w.o.truncate(save);
            }
            // 不変条件と方針の例（言葉の意味を、この仕様の中身でつかめるように）
            let inv = s.models.iter().filter(|d| has(&d.path)).flat_map(|d| d.value.aggregates.iter().flat_map(move |a| a.invariants.iter().map(move |i| (d, a, i)))).next();
            let pol = s.models.iter().filter(|d| has(&d.path)).flat_map(|d| d.value.policies.iter().map(move |p| (d, p))).next();
            let mut ex = String::new();
            if let Some((d, a, i)) = inv {
                ex.push_str(&format!("<li>不変条件の例（{}の集約 {}）：{}</li>", esc(&super::ctx_label(s, &d.value.context)), term_of(s, &a.name), esc(&i.statement)));
            }
            if let Some((d, p)) = pol {
                ex.push_str(&format!("<li>方針の例（{}。{}）：{}</li>", esc(&super::ctx_label(s, &d.value.context)), esc(&p.name), esc(&p.statement)));
            }
            if !ex.is_empty() {
                w.p(&format!("<ul class=\"examples\">{ex}</ul>"));
            }
        }
        "strategy" => {
            if let Some(d) = &s.context_map {
                let cm = &d.value;
                let trs: usize = cm.relations.iter().map(|r| r.translations.len()).sum();
                let terms = s.glossary.as_ref().map_or(0, |g| g.value.terms.len());
                let names: Vec<String> = cm.contexts.iter().map(|c| super::ctx_label(s, &c.name)).collect();
                w.p(&format!(
                    "<table class=\"kv\"><tr><th>コンテキスト</th><td>{} つ（{}）</td></tr><tr><th>関係</th><td>{} 件</td></tr><tr><th>変換</th><td>{trs} 件{}</td></tr><tr><th>業務の用語</th><td>{terms} 語</td></tr></table>",
                    names.len(),
                    esc(&names.join("、")),
                    cm.relations.len(),
                    if trs == 0 { "（コンテキストをまたいでも、値の書き方を変えない）" } else { "" }
                ));
            }
            contract_summary(w, "sheet-public", "外部に公開しているもの（公開契約）", "使う人・使うもの", "外部に公開しているものはありません（仕様に明記）。", "strategy", super::contracts::public(s));
            // コンテキストどうしの関係（どこからどこへ、何を渡すか）。全体図として、流れより先に置く
            if let Some(d) = &s.context_map
                && !d.value.relations.is_empty()
            {
                w.h3("sheet-relations", "コンテキストどうしの関係");
                w.p("<p class=\"lead2\">矢印は値を渡す向きです。コードの依存は、受け取る側から渡す側へだけ認めます（sdh コマンドが CONTEXT-BOUNDARY で検査する）。両方向に関係がある 2 つのコンテキストは、どちらの向きの依存も認められます。</p>");
                let save = w.o.len();
                w.p("<details class=\"tbl\"><summary>関係ごとの「渡すもの」を表で見る（図の矢印 1 本が 1 行）</summary>");
                w.table_head(&["関係", "渡す側 → 受け取る側", "渡すもの"]);
                for r in &d.value.relations {
                    w.tr(
                        &format!("sum-{}", r.id),
                        &format!("関係 {}（{} → {}）", r.id, super::ctx_label(s, &r.upstream), super::ctx_label(s, &r.downstream)),
                        &[esc(&r.id), format!("{} → {}", esc(&super::ctx_label(s, &r.upstream)), esc(&super::ctx_label(s, &r.downstream))), carries_text(s, &r.carries)],
                    );
                }
                w.table_end();
                w.p("</details>");
                if design {
                    w.o.truncate(save);
                    w.p("<p class=\"lead2\">関係ごとに何を渡すかは、上の図の矢印にマウスを載せると、図の横に出ます。</p>");
                }
            }
            // 関係が 1 つも無くても、流れがあれば見出しを置く（要判断事項の「見る」の行き先）
            if !s.flows.is_empty() || s.context_map.as_ref().is_some_and(|d| !d.value.relations.is_empty()) {
                w.h3("sheet-flows", "流れ（コンテキストの間で値が受け渡される順序）");
            }
            if !s.flows.is_empty() {
                // 全部の約束の許容差が同じなら、列にせず 1 文で言う（同じ値の列は読む手がかりにならない）
                let all_tols: BTreeSet<String> = s.flows.iter().flat_map(|d| d.value.end_to_end.iter().map(|p| super::tolerance_text(p.tolerance))).collect();
                if all_tols.len() == 1 {
                    w.p(&format!("<p class=\"lead2\">どの流れの通しの約束も、許容差は {} です。{}</p>", esc(all_tols.iter().next().map(String::as_str).unwrap_or("")), super::DRIFT_NOTE));
                }
                let mut cols = vec!["流れ", "経路", "通しの約束"];
                if all_tols.len() > 1 {
                    cols.push("許容差");
                }
                cols.push("違う理由");
                let save = w.o.len();
                w.p("<details class=\"tbl\"><summary>流れごとの件数を表で見る（要点の流れの帯と同じ流れ）</summary>");
                w.table_head(&cols);
                for d in &s.flows {
                    let fl = &d.value;
                    let tols: BTreeSet<String> = fl.end_to_end.iter().map(|p| super::tolerance_text(p.tolerance)).collect();
                    let ind = fl.end_to_end.iter().filter(|p| individual(&p.rationale)).count();
                    let route = fl.steps.iter().map(|st| super::ctx_label(s, &st.context)).collect::<Vec<_>>().join(" → ");
                    let mut cells = vec![format!("<a href=\"{}\">{}</a> {}", detail_href(&v.bundle, "all", &format!("flow-{}", fl.id)), esc(&fl.id), esc(&fl.title)), esc(&route), fl.end_to_end.len().to_string()];
                    if all_tols.len() > 1 {
                        cells.push(esc(&tols.into_iter().collect::<Vec<_>>().join("・")));
                    }
                    cells.push(ind.to_string());
                    w.tr(&format!("sum-{}", fl.id), &format!("要約 {}：{}", fl.id, fl.title), &cells);
                }
                w.table_end();
                w.p("</details>");
                if design {
                    w.o.truncate(save);
                    w.p("<p class=\"lead2\">流れごとの経路は、上の図の「流れを再生」で、値がやり取りされる順番として見られます。</p>");
                }
            }
        }
        "field" => {
            if let Some(d) = &s.field {
                let f = &d.value;
                let c = f.code.clone().unwrap_or_default();
                let readers: Vec<String> = c.readers.iter().map(|r| format!("{}（{}）", r.lang, if r.by == "telescope" { "sdh コマンドが読む" } else { "AI が読む" })).collect();
                w.p(&format!(
                    "<table class=\"kv\"><tr><th>検査するコンテキスト</th><td>{} つ（{}）</td></tr><tr><th>検査するフォルダー</th><td>{}</td></tr><tr><th>層（コードを役割で分けたもの）</th><td>{}</td></tr><tr><th>読み方</th><td>{}</td></tr><tr><th>検査しないもの（検査対象外）</th><td>{} 件</td></tr></table>",
                    f.contexts.len(),
                    esc(&f.contexts.iter().map(|c| super::ctx_label(s, c)).collect::<Vec<_>>().join("、")),
                    codes(&c.include),
                    {
                        let mut ls: Vec<&str> = vec![];
                        for m in &c.contexts {
                            if !ls.contains(&m.layer.as_str()) {
                                ls.push(&m.layer);
                            }
                        }
                        format!("{} つ（{}）", ls.len(), esc(&ls.iter().map(|l| layer_label(l)).collect::<Vec<_>>().join("、")))
                    },
                    esc(&readers.join("、")),
                    f.out_of_field.len()
                ));
                contract_summary(w, "sheet-uses", "使っている外部の公開契約", "提供元", "外部の公開契約は使っていません（仕様に明記）。", "field", super::contracts::used(s));
                // sdh コマンドがコードで何を検査するか（割り当てや読み方を判断するための前提）
                if f.laws.iter().any(|l| l.starts_with("builtin/")) {
                    let items: String = CODE_LAWS.iter().map(|(id, m)| format!("<li>{}：{}</li>", esc(m), code(id))).collect();
                    w.p(&format!("<p class=\"lead2\">sdh コマンドがコードで検査すること（組み込みの法則のうち、主なもの）：</p><ul class=\"examples\">{items}</ul>"));
                }
            }
        }
        _ => {
            // 変更要求は小さいので、本文（変更要求と、影響する要素）をそのまま載せる
            let d = render_detail(s, v, "all");
            if let (Some(a), Some(b)) = (d.html.find("</h1>"), d.html.find("<footer>")) {
                w.p(&d.html[a + "</h1>".len()..b]);
            }
            for t in d.targets {
                if !w.targets.iter().any(|(x, _)| x == &t.0) {
                    w.targets.push(t);
                }
            }
        }
    }
    // 共通の理由で決めた要素は、1 件ずつは出さない（人が読む代わりに、どう保証されているかを示す）
    if let Some(c) = common {
        // この工程成果物が決める種類の要素だけを数える（前の工程の再掲の分は、前の工程で決めたもの）
        let own: &[&str] = match kind {
            "model" => &["不変条件", "方針"],
            "feature" | "verify" => &["要求"],
            _ => &["通しの約束", "変換"],
        };
        let els: Vec<(&'static str, String, String)> = super::bundle_elements(s, &v.files).into_iter().filter(|(k, _, _)| own.contains(k)).collect();
        let (_, breakdown) = super::common_breakdown(&els, c);
        let mut t = format!(
            "<b>共通の理由</b>：多くの要素（要求・不変条件・方針・通しの約束など、ID を持つルール）は、同じ理由「{}」で決めています。内訳は {}。1 件ずつの内容は全文で読めます。表の「違う理由」は、この理由と違う理由で決めた要素の数です。",
            esc(c),
            esc(&breakdown)
        );
        if let Some(r) = v.verify.as_ref().and_then(|vi| vi.receipt.as_ref()) {
            let acs = super::all_acceptance(s);
            let ok = acs.iter().filter(|(_, a)| r.results.get(a).map(String::as_str) == Some("pass")).count();
            t.push_str(&format!("要求の振る舞いは、受入基準のテスト（{} 件中 {ok} 件合格）で確認しています。受入基準の無い要求は、テストでは確認していません。", acs.len()));
        }
        let a = w.id("common-rationale", "共通の理由");
        w.p(&format!("<div class=\"note\"{a}>{t}</div>"));
    }
}

/// 詳細のページ（工程成果物の全文の一部）。part は detail_parts の鍵。"*" はすべて。
pub fn render_detail(s: &Spec, v: &View, part: &str) -> Rendered {
    // 同じ中身（ハッシュ値）と同じコンテキストなら、作った結果を使い回す（要判断事項の一覧・一覧・書き出しで、同じ詳細を何度も作らないように）
    let key = format!("{}\n{}\n{}\n{}", s.root.display(), v.bundle, fingerprint(v), part);
    if let Some(r) = DETAIL_CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return r;
    }
    let r = render_detail_uncached(s, v, part);
    DETAIL_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 64 {
            c.clear();
        }
        c.insert(key, r.clone());
    });
    r
}

thread_local! {
    /// 詳細のページの、作った結果（コンテキストごと）。
    static DETAIL_CACHE: RefCell<BTreeMap<String, Rendered>> = const { RefCell::new(BTreeMap::new()) };
}

fn render_detail_uncached(s: &Spec, v: &View, part: &str) -> Rendered {
    let _blocks = BlocksGuard::set(&v.files);
    let kind = kind_of(&v.bundle).to_string();
    let common = super::common_rationale(super::bundle_rationales(s, &v.files).iter().map(String::as_str));
    // 今のコミットの受領証が無ければ、いちばん新しい受領証の結果を、その旨を添えて見せる。受領証が 1 つも無くても、
    // 実装と検証の表には「実際の結果」の列を出す（機能仕様と同じ表にしない）
    let receipt = v.verify.as_ref().and_then(|vi| vi.receipt.clone().or_else(|| vi.latest.clone()));
    let old_receipt = v.verify.as_ref().is_some_and(|vi| vi.receipt.is_none()) && receipt.is_some();
    let results = v.verify.as_ref().map(|_| receipt.as_ref().map(|r| r.results.clone()).unwrap_or_default());
    let mut w = W { common: common.clone(), results, receipt, old_receipt, root: s.root.clone(), ..Default::default() };
    let files = part_files(s, v, part);
    let in_part = |p: &str| files.iter().any(|(f, _)| f == p);
    if part == "prev" || (part == "*" && detail_parts(s, v).iter().any(|(k, _)| k == "prev")) {
        reprint_head(&mut w, s, v, &kind);
    } else if kind == "feature" {
        // 前の工程の再掲のページが無ければ、最初のページに置く（要判断事項の R3 の「見る」の行き先）
        let parts = detail_parts(s, v);
        if !parts.iter().any(|(k, _)| k == "prev") && (part == "*" || parts.first().is_some_and(|(k, _)| k == part)) {
            flows_coverage(&mut w, s, v);
        }
    }
    let mut models_done = false;
    let rank = |p: &str| -> usize {
        ["spec/field.yaml", "spec/strategic/context-map.yaml", "spec/strategic/glossary.yaml", "spec/flows/", "spec/contexts/", "spec/laws.yaml", "spec/polestars.yaml", "spec/features/", "spec/changes/"]
            .iter()
            .position(|k| p.starts_with(k))
            .unwrap_or(9)
    };
    let mut ordered = files.clone();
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
                let vm = View { files: v.files.iter().filter(|(p, _)| in_part(p)).cloned().collect(), ..v.clone() };
                models(&mut w, s, &vm);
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
    if part == "quality" {
        quality_full(&mut w, s);
    }
    let mut head = String::new();
    if let Some(c) = &common {
        head.push_str(&format!(
            "<div class=\"note\" id=\"common-rationale\"><b>共通の理由</b>：多くの要素に共通の理由「{}」は、表では<span class=\"cmn\">共通の理由</span>と略します。そのあとに「補足：」として続く文が、その要素だけの理由です。数と内訳は、概要の要約にあります。</div>",
            esc(c)
        ));
        w.targets.insert(0, ("common-rationale".to_string(), "共通の理由".to_string()));
    }
    let body = link_ids(&mark_terms(&w.o, &adr_titles(s), &term_notes(s)), &w.targets);
    let parts = detail_parts(s, v);
    let label = parts.iter().find(|(k, _)| k == part).map(|(_, l)| l.clone()).unwrap_or_else(|| "全文".into());
    // ほかの部分へは、前・次と、畳んだ一覧で行く（全部のリンクを並べると、ページの頭が埋まるため）
    let pos = parts.iter().position(|(k, _)| k == part);
    let prev_next = |o: Option<&(String, String)>, mark: &str| o.map(|(k, l)| format!("<a href=\"{}\">{mark} {}</a>", detail_href(&v.bundle, k, ""), esc(&super::head_of(l, 30)))).unwrap_or_default();
    let prev_l = pos.and_then(|i| i.checked_sub(1)).and_then(|i| parts.get(i));
    let next_l = pos.and_then(|i| parts.get(i + 1));
    let all: String = parts.iter().map(|(k, l)| if k == part { format!("<li><b>{}</b></li>", esc(l)) } else { format!("<li><a href=\"{}\">{}</a></li>", detail_href(&v.bundle, k, ""), esc(l)) }).collect();
    let nav = if parts.len() > 1 {
        format!("<span class=\"pn\">{}</span><span class=\"pn\">{}</span><details class=\"allparts\"><summary>ほかの部分へ（{} ページ）</summary><ul>{all}</ul></details>", prev_next(prev_l, "←"), prev_next(next_l, "→"), parts.len())
    } else {
        String::new()
    };
    let toc: String = w.toc.iter().map(|(id, l)| format!("<li><a href=\"#{}\">{}</a></li>", esc(id), esc(l))).collect();
    let no = with_no(&bundle_name(&v.bundle));
    let gnav = gnav(&v.bundle, Here::Detail(&label));
    let html = format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>{}詳細：{}</title><style>{CSS}{FIG_CSS}</style></head><body><div class=\"layout\"><nav class=\"toc\"><div class=\"tt\">目次</div><ol>{toc}</ol></nav><main>\
{gnav}<div class=\"nav dnav\">{nav}</div>\
<h1>{}<span class=\"sub\">全文：{}</span></h1>{}{head}{body}\
<footer>sdh が YAML から機械的に作成。表示のハッシュ値 {}</footer></main></div><script>{OPEN_JS}{FIG_JS}</script></body></html>\n",
        esc(&no),
        esc(&label),
        esc(&bundle_name(&v.bundle)),
        esc(&label),
        files_line(&files.iter().map(|x| (*x).clone()).collect::<Vec<_>>()),
        fingerprint(v)
    );
    Rendered { html, targets: w.targets, changes: None, chars: 0 }
}

/// 設計判断の記録（ADR）のページ。要判断事項の一覧の「判断の材料」から開く。見つからなければ、そう書く。
pub fn render_adr(s: &Spec, id: &str) -> String {
    let body = match s.decisions.iter().find(|d| d.value.id == id) {
        Some(d) => {
            let text = std::fs::read_to_string(s.root.join(&d.path)).unwrap_or_default();
            // 先頭の YAML（--- で囲む）は、題名と関係として出し、本文はそのまま出す
            let rest = text.strip_prefix("---").and_then(|t| t.split_once("\n---").map(|(_, r)| r.trim_start_matches('-'))).unwrap_or(&text);
            let rejected: String = d.value.rejected.iter().map(|r| format!("<li>{}：{}</li>", esc(&r.option), esc(&r.reason))).collect();
            format!(
                "<h1>{}<span class=\"sub\">設計判断の記録</span></h1><p class=\"lead2\">{}（{}）</p>{}<pre class=\"adr\">{}</pre>",
                esc(&d.value.title),
                esc(&d.value.id),
                code(&d.path),
                if rejected.is_empty() { String::new() } else { format!("<h2>選ばなかった案</h2><ul>{rejected}</ul>") },
                esc(rest.trim())
            )
        }
        None => format!("<h1>{}<span class=\"sub\">設計判断の記録</span></h1><p class=\"warnbox\">{} は、spec/decisions/ にありません。理由の文が挙げているのに記録が無いので、書いた人に確認してください。</p>", esc(id), esc(id)),
    };
    solo_page(&format!("{id} 設計判断の記録"), &format!("{}{body}", gnav("", Here::Other("設計判断の記録"))))
}

/// AI の目視の結果のページ（.sdh/visual/ の記録を、出典つきで並べる）。検査範囲の要判断事項の一覧の「判断の材料」から開く。
pub fn render_visual(root: &std::path::Path) -> String {
    let mut body = format!("{}<h1>AI の目視の結果<span class=\"sub\">.sdh/visual/</span></h1><p class=\"lead2\">sdh コマンドが読めない言語のファイルを、AI が読んで記録したものです。1 行が 1 つの記録で、「出典」が元のファイルの場所です。全部を照らす必要はありません。気になる元のファイルを 1〜2 件選び、記録と元のファイルが合っているかを見ます。</p>", gnav("", Here::Other("AI の目視の結果")));
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(root.join(".sdh/visual")).map(|it| it.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ndjson")).collect()).unwrap_or_default();
    files.sort();
    if files.is_empty() {
        body.push_str("<p>まだありません。</p>");
    }
    let field = |l: &str, k: &str| regex::Regex::new(&format!(r#""{k}"\s*:\s*"((?:[^"\\]|\\.)*)""#)).ok().and_then(|re| re.captures(l).map(|c| c[1].to_string())).unwrap_or_default();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let rows: String = text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let t = field(l, "target");
                let peer = if t.is_empty() { "（相手なし）".to_string() } else { code(&t) };
                format!("<tr><td>{}</td><td>{}</td><td>{peer}</td><td>{}</td></tr>", code(&field(l, "subject")), esc(&visual_what(&field(l, "axis"), &field(l, "predicate"))), code(&field(l, "source")))
            })
            .collect();
        let n = text.lines().filter(|l| !l.trim().is_empty()).count();
        let mut srcs: Vec<String> = text.lines().map(|l| field(l, "source")).map(|x| x.split(':').next().unwrap_or("").to_string()).filter(|x| !x.is_empty()).collect();
        srcs.sort();
        srcs.dedup();
        body.push_str(&format!(
            "<h2>{}</h2><p>記録 {n} 件。元のファイル：{}</p><details><summary>記録の一覧（{n} 件）を開く</summary><div class=\"scroll\"><table><thead><tr><th>対象</th><th>何を</th><th>相手</th><th>出典</th></tr></thead><tbody>{rows}</tbody></table></div></details>",
            esc(&f.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default()),
            srcs.iter().map(|x| code(x)).collect::<Vec<_>>().join(" ")
        ));
    }
    solo_page("AI の目視の結果", &body)
}

/// 原文のページ（工程成果物のファイルの中身）。
pub fn render_raw(v: &View) -> String {
    let mut body = format!(
        "{}<h1>{}<span class=\"sub\">原文</span></h1><p class=\"lead2\">工程成果物のファイルの内容です（要判断事項の一覧・要約・詳細は、これを図と表に起こしたものです）。</p>",
        gnav(&v.bundle, Here::Raw),
        esc(&bundle_name(&v.bundle))
    );
    // ファイルごとに目印（file-<パス>）を付け、字数を見せる。リンクで目印へ来たら、そのファイルを開く
    for (p, t) in &v.files {
        let n = t.chars().filter(|c| !c.is_whitespace()).count();
        body.push_str(&format!("<details id=\"file-{}\"><summary>{}（{} 字）</summary><pre>{}</pre></details>", esc(p), esc(p), fmt_n(n), esc(t)));
    }
    body.push_str("<script>(function(){var d=document.getElementById(decodeURIComponent(location.hash.slice(1)));if(d&&d.tagName==='DETAILS'){d.open=true;d.scrollIntoView();}})();</script>");
    solo_page(&format!("{}原文", with_no(&bundle_name(&v.bundle))), &body)
}

/// 設計判断（ADR）の ID → 題名。
fn adr_titles(s: &Spec) -> BTreeMap<String, String> {
    s.decisions.iter().map(|d| (d.value.id.clone(), format!("{}：{}", d.value.id, d.value.title))).collect()
}

/// 注を付ける言葉と意味。sdh の仕組みの言葉（TERMS）に、仕様の業務の用語（glossary。コンテキストごとの意味を並べる）を足す。
fn term_notes(s: &Spec) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = TERMS.iter().map(|(t, m)| (t.to_string(), m.to_string())).collect();
    if let Some(g) = &s.glossary {
        for t in &g.value.terms {
            // 2 字以下の言葉（「対象」など）は普通の言葉と取り違えやすいので、注を付けない
            if t.term.chars().count() <= 2 || out.iter().any(|(x, _)| x == &t.term) {
                continue;
            }
            // 注は短く保つ（マウスを載せるたびに読む量になるので）。意味がコンテキストごとに違う言葉は、最初の意味だけを出し、残りは言葉の一覧へ送る
            // 長い意味は、上限より前の区切り（、）で切る。括弧の中で切れたら、開き括弧の前まで戻す
            let cut = |x: String| -> String {
                let body = x.trim_end_matches("（続きは詳細）");
                if body.chars().count() <= NOTE_MAX {
                    return x;
                }
                let mut head: String = body.chars().take(NOTE_MAX).collect();
                if let Some(i) = head.rfind('、') {
                    head.truncate(i);
                }
                if head.matches('（').count() > head.matches('）').count() {
                    if let Some(i) = head.rfind('（') {
                        head.truncate(i);
                    }
                }
                format!("{head}…")
            };
            let Some(first) = t.meanings.first() else { continue };
            let mut m = format!("{}での意味：{}", super::ctx_label(s, &first.context), cut(super::first_sentence(&first.definition)));
            if t.meanings.len() > 1 {
                m.push_str(&format!("（ほか {} つのコンテキストでは別の意味）", t.meanings.len() - 1));
            }
            out.push((t.term.clone(), m));
        }
    }
    // 長い言葉を先に当てる（「作成の要求」の中の「要求」に、別の意味の注を付けないため）
    out.sort_by(|a, b| b.0.chars().count().cmp(&a.0.chars().count()));
    out
}

/// 本文で言葉が初めて出る所に、意味を添える（マウスを載せると出る）。タグ・コード・見出しの中は変えない。
/// 長い言葉が当たった所の中では、短い言葉は当てない。
fn mark_terms(html: &str, adrs: &BTreeMap<String, String>, notes: &[(String, String)]) -> String {
    let adr = regex::Regex::new(r"ADR-[0-9]+(?:-[A-Z][A-Z0-9]*)*").expect("正規表現");
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let tag = regex::Regex::new(r"(?s)<[^>]+>").expect("正規表現");
    let mut out = String::with_capacity(html.len() + 1024);
    let mut last = 0;
    // 中を変えない要素（入れ子の深さ）
    let mut skip = 0i32;
    for m in tag.find_iter(html) {
        let text = &html[last..m.start()];
        if skip == 0 && !text.trim().is_empty() {
            // 長い言葉から順に、当たった範囲を取っていく。注を付けるのは、その言葉の最初の 1 回だけ
            let mut taken: Vec<(usize, usize)> = vec![];
            let mut hits: Vec<(usize, usize, String)> = vec![];
            for (term, meaning) in notes {
                let mut from = 0;
                while let Some(i) = text[from..].find(term.as_str()).map(|i| i + from) {
                    let e = i + term.len();
                    from = e;
                    if taken.iter().any(|(a, b)| i < *b && *a < e) {
                        continue;
                    }
                    // 英字の言葉は、語の途中（「ADR-0001」の「ADR」など）には当てない
                    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
                    let entity = text[..i].ends_with('&') || text[e..].starts_with(';');
                    if term.is_ascii() && (entity || word(text[..i].chars().last()) || word(text[e..].chars().next())) {
                        continue;
                    }
                    taken.push((i, e));
                    if !seen.contains(term.as_str()) {
                        seen.insert(term.as_str());
                        hits.push((i, term.len(), format!("<dfn class=\"t\" title=\"{}\">{}</dfn>", esc(meaning), esc(term))));
                    }
                }
            }
            for m in adr.find_iter(text) {
                if let Some(title) = adrs.get(m.as_str())
                    && !taken.iter().any(|(a, b)| m.start() < *b && *a < m.end())
                {
                    hits.push((m.start(), m.len(), format!("<dfn class=\"t\" title=\"{}\">{}</dfn>", esc(title), m.as_str())));
                }
            }
            hits.sort_by_key(|h| h.0);
            let mut t = String::new();
            let mut at = 0;
            for (i, n, rep) in hits {
                if i < at {
                    continue;
                }
                t.push_str(&text[at..i]);
                t.push_str(&rep);
                at = i + n;
            }
            t.push_str(&text[at..]);
            out.push_str(&t);
        } else {
            out.push_str(text);
        }
        let tg = m.as_str();
        let name: String = tg.trim_start_matches(['<', '/']).chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        if matches!(name.as_str(), "code" | "pre" | "script" | "style" | "svg" | "a" | "h1" | "h2" | "h3" | "summary" | "dfn" | "dt") && !tg.ends_with("/>") {
            skip += if tg.starts_with("</") { -1 } else { 1 };
            skip = skip.max(0);
        }
        out.push_str(tg);
        last = m.end();
    }
    out.push_str(&html[last..]);
    out
}

/// リンク先が畳んだ囲み（details）の中にあるときは、開いてから移る。
const OPEN_JS: &str = "(function(){function op(h){const el=h&&document.getElementById(decodeURIComponent(h.slice(1)));if(!el)return;let p=el.parentElement;while(p){if(p.tagName==='DETAILS')p.open=true;p=p.parentElement;}}document.addEventListener('click',e=>{const a=e.target.closest&&e.target.closest('a[href^=\"#\"]');if(a)op(a.hash);});op(location.hash);})();";

/// 名前の後ろに「の」を付ける。名前が ID で終わる（例「機能仕様 FEAT-0001」）ときだけ、ID と「の」の間を空ける。
pub fn with_no(name: &str) -> String {
    let sep = if name.chars().last().is_some_and(|c| c.is_ascii_alphanumeric()) { " " } else { "" };
    format!("{name}{sep}の")
}

/// 対象のファイルの行。多いときは件数だけを出し、一覧は畳む。
fn files_line(files: &[(String, String)]) -> String {
    if files.is_empty() {
        return String::new();
    }
    if files.len() <= 3 {
        let list: String = files.iter().map(|(p, _)| code(p)).collect::<Vec<_>>().join(" ");
        return format!("<p class=\"files\">対象のファイル：{list}</p>");
    }
    let list: String = files.iter().map(|(p, _)| format!("<li>{}</li>", code(p))).collect();
    format!("<details class=\"files\"><summary>対象のファイル：{} 件</summary><ul>{list}</ul></details>", files.len())
}

/// 層の名前の読み方（よく使う名前だけ。ほかは名前のまま）。
fn layer_label(l: &str) -> String {
    let m = match l {
        "domain" => "業務の規則",
        "application" => "手順",
        "infrastructure" => "外とのやり取り",
        "presentation" => "表示・エントリーポイント",
        _ => "",
    };
    if m.is_empty() { l.to_string() } else { format!("{m}（{l}）") }
}

/// 組み込みの法則のうち、コードを検査する主なもの（docs/03 の意味を短くしたもの）。
const CODE_LAWS: &[(&str, &str)] = &[
    ("LAYER-DIRECTION", "層の依存の向き（業務の規則の層は、ほかの層に依存しない）"),
    ("CONTEXT-BOUNDARY", "コンテキストの境界（関係を宣言していないコンテキストに依存しない。依存は、関係の受け取る側から渡す側へだけ）"),
    ("CARRIES-TYPE", "別のコンテキストのドメイン層の型は、関係の運ぶ値（carries）にあるものだけを使う"),
    ("MODEL-CODE-NAME", "仕様の集約・値オブジェクトの名前と、コードの型の名前が合う"),
    ("GLOSSARY-CODE-NAME", "用語集の code_name と、コードの型の名前が合う"),
    ("AC-TEST", "受入基準ごとに、それを名前に持つテストがある"),
    ("STATE-UNREACHABLE", "集約の状態の遷移に、到達できない状態や、遷移先の無い状態が無い"),
    ("FLOW-THROUGH", "流れに沿って値をやり取りしても、通しの約束が成り立つ"),
    ("POLESTAR-CLEAN", "手本コードが、これらの法則に違反していない"),
];

/// 集約などのコードの名前に、業務の用語（その名前をコードの名前に持つ言葉）を添える。
pub(super) fn term_of(s: &Spec, name: &str) -> String {
    let t = s.glossary.as_ref().and_then(|g| g.value.terms.iter().find(|t| t.code_name == name)).map(|t| t.term.clone());
    match t {
        Some(t) => format!("{}（{}）", esc(&t), esc(name)),
        None => esc(name),
    }
}

/// 関係が渡す値の名前（業務の用語の表に、その名前をコードの名前に持つ言葉があれば添える）。
fn carries_text(s: &Spec, carries: &[String]) -> String {
    let names: BTreeMap<&str, &str> = s.glossary.as_ref().map(|g| g.value.terms.iter().filter(|t| !t.code_name.is_empty()).map(|t| (t.code_name.as_str(), t.term.as_str())).collect()).unwrap_or_default();
    if carries.is_empty() {
        return "―".into();
    }
    // 要判断事項の一覧では業務の用語だけを並べ、多いときは先頭の 5 個のほかを畳む（コードの名前は詳細の表にある）
    let all: Vec<String> = carries.iter().map(|c| match names.get(c.as_str()) { Some(t) => esc(t), None => code(c) }).collect();
    if all.len() <= 5 {
        return all.join("、");
    }
    format!("{}<details class=\"more\"><summary>ほか {} 個</summary>{}</details>", all[..5].join("、"), all.len() - 5, all[5..].join("、"))
}

/// 前の工程の再掲のページの始まり。どの工程のものか、確かめ直す理由、前の工程の状態を出す。
fn reprint_head(w: &mut W, s: &Spec, v: &View, kind: &str) {
    let prev = crate::signoff::previous_bundle(&v.bundle);
    let what = match kind {
        "model" => "検査範囲と戦略設計",
        _ => "関わる流れと戦術設計",
    };
    let st = crate::signoff::evaluate(s, &prev, crate::cli::VERSION);
    let state = if st.status == crate::signoff::VALID {
        format!("前の工程（{}）の{}は有効です（記録の後に変わっていません）。読み直す必要はありません。", bundle_name(&prev), crate::signoff::kind_text(&st.kind))
    } else {
        format!("前の工程（{}）の{}は、まだ有効ではありません（{}）。", bundle_name(&prev), crate::signoff::kind_text(&st.kind), if st.status == crate::signoff::STALE { "失効" } else { "まだ記録が無い" })
    };
    let a = w.id("reprint", "前の工程の再掲");
    w.p(&format!("<div class=\"note\"{a}>このページは、前の工程の再掲です（{what}）。{}の承認では、この工程が使う前の工程の内容も確認し直します。{state}</div>", esc(&bundle_name(&v.bundle))));
    if matches!(kind, "feature" | "verify") {
        flows_coverage(w, s, v);
    }
}

/// 機能仕様に入る流れと、入らない流れ（どの要求も関わらない流れ）。
fn flows_coverage(w: &mut W, s: &Spec, v: &View) {
    if s.flows.is_empty() {
        return;
    }
    let (inc, exc): (Vec<_>, Vec<_>) = s.flows.iter().partition(|d| v.files.iter().any(|(p, _)| p == &d.path));
    let names = |xs: &[&crate::spec::Doc<crate::spec::Flow>]| -> String {
        if xs.is_empty() {
            return "なし".into();
        }
        xs.iter().map(|d| format!("{}（{}）", code(&d.value.id), esc(&d.value.title))).collect::<Vec<_>>().join("、")
    };
    let a = w.id("feat-flows", "機能仕様に入る流れと入らない流れ");
    w.p(&format!(
        "<div class=\"note\"{a}>流れ {} 本のうち、機能仕様の要求が関わる {} 本を下に載せます。<div>載せる流れ：{}</div><div>載せない流れ（どの要求も関わらない）：{}</div></div>",
        s.flows.len(),
        inc.len(),
        names(&inc),
        names(&exc)
    ));
}

/// 本文の中の ID（`REQ-0001-01` など）を、その要素の場所へのリンクにし、名前を添える（マウスを載せると出る）。
fn link_ids(html: &str, targets: &[(String, String)]) -> String {
    let re = regex::Regex::new(r"<code>((REQ|AC|INV|POL|FLOW|E2E|REL|TR|FEAT|CHG)-[0-9]+(?:-[0-9]+)*)</code>").expect("正規表現");
    let ids = regex::Regex::new(r#"\sid="([^"]+)""#).expect("正規表現");
    let labels: BTreeMap<&str, &str> = targets.iter().map(|(i, l)| (i.as_str(), l.as_str())).collect();
    // id の付いた要素の位置（ID の直前の要素を引くため）
    let marks: Vec<(usize, &str)> = ids.captures_iter(html).map(|c| (c.get(0).expect("一致").start(), c.get(1).expect("id").as_str())).collect();
    let mut out = String::new();
    let mut last = 0;
    for c in re.captures_iter(html) {
        let m = c.get(0).expect("一致");
        let t = format!("{}-{}", c[2].to_ascii_lowercase(), &c[1]);
        let Some(label) = labels.get(t.as_str()) else { continue };
        // その要素の中の ID（表の行の 1 列目など）は、自分へのリンクにしない
        let k = marks.partition_point(|(p, _)| *p < m.start());
        if k > 0 && marks[k - 1].1 == t {
            continue;
        }
        out.push_str(&html[last..m.start()]);
        out.push_str(&format!("<a class=\"idl\" href=\"#{}\" title=\"{}\">{}</a>", esc(&t), esc(label), m.as_str()));
        last = m.end();
    }
    out.push_str(&html[last..]);
    out
}

/// このページの用語（sdh の仕組みの言葉と、設計の言葉）。docs/00-terms.md の意味を短くしたもの。
const TERMS: &[(&str, &str)] = &[
    ("コンテキスト", "業務を分けた範囲。範囲ごとに、使う用語と規則を決める（同じ用語でも、コンテキストが違えば意味が違ってよい）"),
    ("層", "コードを役割ごとに分けたもの（業務の規則・手順・外とのやり取り・表示など）"),
    ("コード解析", "sdh コマンドがコードを機械で読むこと。同じコードなら必ず同じ結果になる"),
    ("目視", "AI がコードを読むこと。結果は出典付きのファイルに固定してから使う"),
    ("未観測", "まだ検査していない・検査できなかったこと。安全とも、エラーとも判定しない"),
    ("検査対象外", "このシステムの動作に関わるのに、sdh コマンドが検査できないもの"),
    ("法則", "コードを読んだ結果から、違反を見つける判定の規則"),
    ("流れ", "業務の値が、どのコンテキストからどのコンテキストへ、どの順でやり取りされるか"),
    ("通しの約束", "流れの始めから終わりまで守る約束"),
    ("許容差", "流れの始めの値と終わりの値の違い（ずれ）を、どこまで認めるかの上限。0 は、必ず一致させる"),
    ("変換", "値を別のコンテキストへやり取りするときに、書き方（単位・丸めなど）を変える規則"),
    ("集約", "一緒に更新しないと不変条件を満たさなくなるデータと処理を、1 つにまとめた単位"),
    ("不変条件", "集約がいつも守るルール"),
    ("方針", "手順のルール（どの順に、何をするか）"),
    ("値オブジェクト", "業務の値の型（書き方の規約を持つ）"),
    ("手本コード", "真似てよいコードの手本"),
    ("要求", "システムがしなければならないこと（ID は REQ-…）"),
    ("受入基準", "要求が合格になる条件。前提・操作・結果の組で、自動のテストで確認する（ID は AC-…）"),
    ("受領証", "テストを実行した結果を、受入基準ごとの合否として記録したもの"),
    ("要素", "仕様の中で ID を持つルール（要求・不変条件・方針・通しの約束など）"),
    ("ADR", "設計判断の記録（spec/decisions/ にある。なぜそう決めたかと、選ばなかった案を残す）"),
    ("共通の理由", "多くの要素が同じ理由で決めているときの、その理由"),
    ("審査", "人が確認して、次の工程へ進めてよいと記録すること。書いた人がしてもよい"),
    ("承認", "書いた人以外が確認して、次の工程へ進めてよいと記録すること"),
];

/// このページの用語の囲み（本文に出てくる言葉だけ）。
fn terms_box(body: &str) -> String {
    let tags = regex::Regex::new(r"<[^>]+>").expect("正規表現");
    let text = tags.replace_all(body, "");
    let used: Vec<&(&str, &str)> = TERMS.iter().filter(|(t, _)| text.contains(t)).collect();
    if used.is_empty() {
        return String::new();
    }
    let rows: String = used.iter().map(|(t, m)| format!("<dt>{}</dt><dd>{}</dd>", esc(t), esc(m))).collect();
    format!("<details class=\"terms\" id=\"terms\"><summary>このページの用語（{} 語）</summary><dl>{rows}</dl></details>", used.len())
}

pub fn purpose(bundle: &str) -> &'static str {
    match bundle.split(':').next().unwrap_or("") {
        "field" => "sdh コマンドが検査するものと、検査の対象外と明記するもの",
        "strategy" => "業務をどのコンテキストに分けるかと、コンテキストどうしの関係",
        "model" => "コンテキストごとの規則",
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
        "field" => "検査範囲",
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

// ---------------------------------------------------------------- 検査範囲

fn field(w: &mut W, s: &Spec, src: &Src) {
    let Some(d) = &s.field else { return };
    let f = &d.value;
    let code_ = f.code.clone().unwrap_or_default();
    let maps = &code_.contexts;
    let titles: BTreeMap<&str, &str> = s.context_map.as_ref().map(|c| c.value.contexts.iter().map(|x| (x.name.as_str(), x.title.as_str())).collect()).unwrap_or_default();

    // 検査するフォルダー（図）
    w.h2("field-scope", "検査するフォルダー");
    w.p("<p class=\"lead2\">緑の枠の中のフォルダーにあるコードを、sdh コマンドが検査します。枠の中の箱は、コンテキストです。点線の箱は、枠に含めているのに、どのコンテキストにも割り当てていないフォルダーです。中のコードは検査できず、「未観測」として報告に出ます。</p>");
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
    w.h2("sec-field-contexts", "コンテキストと、コードの保存場所");
    w.p("<p class=\"lead2\">行がコンテキスト、列が層（コードを役割ごとに分けたもの）です。セルに書いたフォルダーのパターン（例 src/identity/domain/**）に一致するファイルを、その行のコンテキストの、その列の層のコードとして検査します。</p>");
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
                let a = w.id(&id, &format!("{c} の {l} の保存場所 {}", m.r#match));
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
        // 「そのほか」は、どれかの言語に値があるときだけ出す（全部が空の列は出さない）
        let any_extra = code_.readers.iter().any(|r| !r.tsconfig.is_empty() || !r.format.is_empty() || !r.copybook_paths.is_empty());
        let any_ext = code_.readers.iter().any(|r| !r.extensions.is_empty());
        let mut cols = vec!["言語", "読み方"];
        if any_ext {
            cols.push("対象のファイル（拡張子・名前）");
        }
        cols.push("文字コード");
        if any_extra {
            cols.push("そのほか");
        }
        w.table_head(&cols);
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
            let mut cells = vec![format!("{}{}", esc(&r.lang), inline_notes(&ns)), esc(reader_by(&r.by))];
            if any_ext {
                cells.push(codes(&r.extensions));
            }
            cells.push(if r.encoding.is_empty() { "utf-8（既定）".into() } else { esc(&r.encoding) });
            if any_extra {
                cells.push(if extra.is_empty() { "―".into() } else { extra.join("<br>") });
            }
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
    let with_meaning = |xs: &[String]| -> String {
        if xs.is_empty() {
            return "―".into();
        }
        xs.iter().map(|x| format!("{}<span class=\"dim\">　{}</span>", code(x), esc(&pattern_meaning(x)))).collect::<Vec<_>>().join("<br>")
    };
    w.p(&format!("<table class=\"kv\"><tr><th>法則（laws）</th><td>{}</td></tr><tr><th>流れ（flows）</th><td>{}</td></tr></table>", with_meaning(&f.laws), with_meaning(&f.flows)));
    if let Some(se) = &f.search {
        w.p(&format!("<p>反例の探索の範囲：{}</p>", search_text(se)));
    }

    contract_section(w, "field-uses", "使っている外部の公開契約", USES_LEAD, "外部の公開契約は使っていません（仕様に明記）。", super::contracts::used(s));

    // 検査対象外（sdh コマンドの検査の対象外と明記するもの）
    w.h2("field-out", &format!("sdh コマンドが検査しないもの（検査対象外。{} 件）", f.out_of_field.len()));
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

/// 検査範囲の法則と流れの書き方の意味（`builtin/*` など）。
fn pattern_meaning(p: &str) -> String {
    match p.split_once('/') {
        Some(("builtin", "*")) => "sdh に組み込みの法則すべて".into(),
        Some(("builtin", x)) => format!("sdh に組み込みの法則 {x}"),
        Some(("project", "*")) => "この案件の法則（spec/laws.yaml）すべて".into(),
        Some(("project", x)) => format!("この案件の法則 {x}"),
        _ if p == "FLOW-*" => "戦略設計に書いたすべての流れ".into(),
        _ if p.ends_with('*') => format!("{} で始まるもの", p.trim_end_matches('*')),
        _ => String::new(),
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
pub(super) fn scope_svg(f: &crate::spec::Field, c: &crate::spec::FieldCode) -> String {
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
    let mut o = format!("<svg viewBox=\"0 0 {total_w} {total_h}\" class=\"fig\" style=\"max-width:calc({total_w}px * 1.25)\" role=\"img\" aria-label=\"検査するフォルダーの図\">");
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
    o.push_str(&format!("<text x=\"{}\" y=\"{}\" class=\"tm\">検査しないもの {} 件</text>", ex_x + 12.0, oy + 27.0, f.out_of_field.len()));
    o.push_str("</svg>");
    o
}

// ---------------------------------------------------------------- 戦略設計

/// このシステムの目的と背景の囲み（書かれていなければ、書かれていないと出す）。
pub fn why_box(s: &Spec, open: bool) -> String {
    let (p, b) = s.context_map.as_ref().map(|d| (d.value.purpose.trim().to_string(), d.value.background.trim().to_string())).unwrap_or_default();
    let purpose = if p.is_empty() { "<span class=\"whymiss\">目的が書かれていません（戦略設計の context-map.yaml の purpose）</span>".to_string() } else { format!("<b>{}</b>", txt(&p)) };
    let back = if b.is_empty() {
        "<p class=\"whymiss\">なぜ作るのか（背景）が書かれていません（context-map.yaml の background）。何のためのシステムかが残らないと、あとで機能を追加する・やめるときの判断の根拠がありません。</p>".to_string()
    } else {
        format!("<div class=\"whyb\">{}</div>", txt(&b))
    };
    let head = match super::system_name(s) {
        Some(n) => format!("このシステム（<b>{}</b>）の目的", esc(&n)),
        None => "このシステムの目的<span class=\"whymiss\">（名前が書かれていません：context-map.yaml の name）</span>".to_string(),
    };
    format!("<div class=\"why\"><div class=\"whyh\">{head}</div><p>{purpose}</p><details{}><summary>なぜ作るのか（背景）</summary>{back}</details></div>", if open || b.is_empty() { " open" } else { "" })
}

/// 公開契約の節（全文）。契約ごとに、欄と、項目の表を並べる。
fn contract_section(w: &mut W, id: &str, title: &str, lead: &str, none: &str, cards: Option<Vec<super::contracts::Card>>) {
    let n = cards.as_ref().map_or(0, Vec::len);
    w.h2(id, &format!("{title}{}", if n > 0 { format!("（{n} 件）") } else { String::new() }));
    w.p(&format!("<p class=\"lead2\">{lead}</p>"));
    let Some(cards) = cards else {
        w.p("<p class=\"whymiss\">書かれていません。</p>");
        return;
    };
    if cards.is_empty() {
        w.p(&format!("<p>{none}</p>"));
    }
    for c in cards {
        w.h3(&c.id, &c.name);
        let rows: String = c.rows.iter().map(|(k, v)| format!("<tr><th>{k}</th><td>{v}</td></tr>")).collect();
        w.p(&format!("<table class=\"kv\">{rows}</table>"));
        w.table_head(&["項目", "内容"]);
        for (i, (a, b)) in c.items.iter().enumerate() {
            w.tr(&format!("{}-{}", c.id, i + 1), &format!("{} {a}", c.name), &[code(a), txt(b)]);
        }
        w.table_end();
    }
}

/// 公開契約の節（概要）。契約ごとに 1 行。くわしくは全文へ。
fn contract_summary(w: &mut W, id: &str, title: &str, who: &str, none: &str, bundle: &str, cards: Option<Vec<super::contracts::Card>>) {
    w.h3(id, title);
    match cards {
        None => w.p("<p class=\"whymiss\">書かれていません。</p>"),
        Some(c) if c.is_empty() => w.p(&format!("<p>{none}</p>")),
        Some(cards) => {
            w.table_head(&["名前", "種類", who, "項目"]);
            for c in cards {
                w.tr(&format!("sum-{}", c.id), &format!("要約 {}", c.name), &[format!("<a href=\"{}\">{}</a>", detail_href(bundle, "all", &c.id), esc(&c.name)), esc(&c.kind), esc(&c.who), format!("{} 件", c.items.len())]);
            }
            w.table_end();
        }
    }
}

const PUBLIC_LEAD: &str = "公開契約とは、このシステムの外にいる人やプログラムが、そのまま使えることを前提にしているものです（コマンド・設定ファイル・API など）。変えると外が困るので、変えるときの約束も書いています。";
const USES_LEAD: &str = "このシステムが動くために使っている、外部の API・サービス・OS の機能と、そのうち使っている操作です。提供元が変えると、このシステムが動かなくなるおそれがあります。提供元の内部の動きは、下の「検査しないもの」にあります。";

fn context_map(w: &mut W, s: &Spec, src: &Src) {
    let Some(d) = &s.context_map else { return };
    let cm = &d.value;

    w.h2("cm-why", "目的と背景");
    w.p(&why_box(s, true));

    w.h2("cm-map", "コンテキスト図");
    if cm.relations.is_empty() {
        w.p("<p class=\"lead2\">関係（relations）が書かれていないので、矢印はありません。</p>");
    } else {
        w.p("<p class=\"lead2\">矢印は、上流（用語や値を決める側）から下流（受け取る側）へ向きます。</p>");
    }
    let rm = super::point::relation_map(s);
    let linked = !rm.is_empty();
    let link_start;
    if linked {
        // 図を上に止めたまま、下の表（コンテキスト・関係・変換）を読む。表の行と図の要素は、マウスを載せると互いに強調する
        w.p(&format!("<div class=\"ilink\"><div class=\"ilink-f\">{rm}<p class=\"ilink-note\">図は、表を読むあいだ画面に固定されています。表の行にマウスを載せると図の同じ所を強調し、図にマウスを載せると関わる行だけが残ります。</p></div><div class=\"ilink-t\">"));
        link_start = w.o.len();
    } else {
        w.p(&format!("<div class=\"card\">{}</div>", map_svg(s)));
        link_start = w.o.len();
    }

    w.h2("sec-cm-contexts", &format!("コンテキスト（{} つ）", cm.contexts.len()));
    w.p(&notes_html(&src.key_notes(&["contexts"])));
    w.table_head(&["名前", "見出しと責務", "状態", "役割", "層"]);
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
        w.table_head(&["ID", "上流 → 下流", "型", "やり取りする値", "状態"]);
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
            w.tr(&format!("rel-{}", r.id), &format!("関係 {}（{} → {}）", r.id, r.upstream, r.downstream), &cells);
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
                    w.rationale(&t.rationale, &t.basis),
                ];
                w.tr(&format!("tr-{}", t.id), &format!("変換 {}", t.id), &cells);
            }
            w.table_end();
        }
    }
    if linked {
        let mut part = w.o.split_off(link_start);
        for c in &cm.contexts {
            part = part.replacen(&format!(" id=\"cm-ctx-{}\"", c.name), &format!(" id=\"cm-ctx-{}\" data-k=\"ctx:{}\"", c.name, esc(&c.name)), 1);
        }
        for r in &cm.relations {
            part = part.replacen(&format!(" id=\"rel-{}\"", r.id), &format!(" id=\"rel-{}\" data-k=\"rel:{} ctx:{} ctx:{}\"", r.id, esc(&r.id), esc(&r.upstream), esc(&r.downstream)), 1);
            for tr in &r.translations {
                part = part.replacen(&format!(" id=\"tr-{}\"", tr.id), &format!(" id=\"tr-{}\" data-k=\"rel:{} ctx:{} ctx:{}\"", tr.id, esc(&r.id), esc(&r.upstream), esc(&r.downstream)), 1);
            }
        }
        w.o.push_str(&part);
        w.p("</div></div>");
    }
    contract_section(w, "sec-public", "外部に公開しているもの（公開契約）", PUBLIC_LEAD, "外部に公開しているものはありません（仕様に明記）。", super::contracts::public(s));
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
        "<svg viewBox=\"0 0 {w} {h}\" class=\"fig\" style=\"max-width:calc({w}px * 1.25)\" role=\"img\" aria-label=\"コンテキスト図\"><defs><marker id=\"ar\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"arh\"/></marker></defs>"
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
    w.h2("sec-glossary", &format!("業務の用語（{} 語）", g.terms.len()));
    w.p("<p class=\"lead2\">同じ用語がコンテキストによって違う意味になるときは、意味を並べて書きます。</p>");
    w.p(&notes_html(&src.key_notes(&["terms"])));
    let mut ctxs: Vec<&str> = vec![];
    for t in &g.terms {
        for m in &t.meanings {
            if !ctxs.contains(&m.context.as_str()) {
                ctxs.push(&m.context);
            }
        }
    }
    let mut cols = vec!["用語", "コードの名前"];
    cols.extend(ctxs.iter().copied());
    w.table_head(&cols);
    for (i, t) in g.terms.iter().enumerate() {
        let ns = src.item_notes(&["terms"], i);
        let mut cells = vec![format!("<b>{}</b>{}", esc(&t.term), inline_notes(&ns)), if t.code_name.is_empty() { "―".into() } else { code(&t.code_name) }];
        for c in &ctxs {
            let defs: Vec<String> = t.meanings.iter().filter(|m| m.context == *c).map(|m| txt(&m.definition)).collect();
            cells.push(if defs.is_empty() { "<span class=\"dim\">―</span>".into() } else { defs.join("<br>") });
        }
        w.tr(&format!("term-{}", t.term), &format!("用語 {}", t.term), &cells);
    }
    w.table_end();
}

fn flow(w: &mut W, s: &Spec, fl: &crate::spec::Flow, src: &Src) {
    w.h2(&format!("flow-{}", fl.id), &format!("流れ {}：{}", fl.id, fl.title));
    w.p(&notes_html(&src.key_notes(&["steps"])));
    w.p(&format!("<p class=\"lead2\">流れがやり取りする値：{}　状態：{}</p>", code(&fl.carries), status_text(&fl.status)));
    // 経路の図。段と段の間に、関係と変換（変わる項目）を書く。
    let rels: BTreeMap<&str, &crate::spec::Relation> = s.context_map.as_ref().map(|c| c.value.relations.iter().map(|r| (r.id.as_str(), r)).collect()).unwrap_or_default();
    // 4 段ごとに折り返す（横に長いまま縮めると、文字が読めなくなる）
    let n = fl.steps.len().max(1);
    let per = 4usize;
    let (bw, bh, gap) = (150.0, 56.0, 120.0);
    let cols = n.min(per);
    let total_w = 16.0 + cols as f64 * bw + (cols as f64 - 1.0).max(0.0) * gap + 16.0;
    let most = fl.steps.iter().filter_map(|st| rels.get(st.via.as_str())).map(|r| r.translations.iter().filter(|t| t.value == fl.carries).count()).max().unwrap_or(0);
    let row_h = 20.0 + bh + 16.0 + most as f64 * 16.0 + 34.0;
    let nrows = n.div_ceil(per);
    let fh = nrows as f64 * row_h - 20.0;
    let mut o = format!(
        "<svg viewBox=\"0 0 {total_w} {fh}\" class=\"fig\" style=\"max-width:calc({total_w}px * 1.25)\" role=\"img\" aria-label=\"流れの図\"><defs><marker id=\"ar2\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"arh\"/></marker></defs>"
    );
    let ctitle = |c: &str| -> String { s.context_map.as_ref().and_then(|d| d.value.contexts.iter().find(|x| x.name == c)).map(|x| if x.title.is_empty() { x.name.clone() } else { x.title.clone() }).unwrap_or_else(|| c.to_string()) };
    let tchg = |via: &str| -> Vec<String> {
        rels.get(via)
            .map(|r| {
                r.translations
                    .iter()
                    .filter(|t| t.value == fl.carries)
                    .map(|t| {
                        let ch: Vec<String> = t.from.keys().chain(t.to.keys()).collect::<BTreeSet<_>>().into_iter().filter(|k| t.from.get(*k) != t.to.get(*k)).map(|k| format!("{k}: {}→{}", t.from.get(k).map_or("―", |v| v), t.to.get(k).map_or("―", |v| v))).collect();
                        format!("{} {}", t.id, if ch.is_empty() { "変化なし".into() } else { ch.join(", ") })
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    for (i, st) in fl.steps.iter().enumerate() {
        let (r, c) = (i / per, i % per);
        let x = 16.0 + c as f64 * (bw + gap);
        let y = 20.0 + r as f64 * row_h;
        o.push_str(&format!("<rect x=\"{x}\" y=\"{y}\" width=\"{bw}\" height=\"{bh}\" rx=\"6\" class=\"ctx\"/>"));
        let title = ctitle(&st.context);
        o.push_str(&format!("<text x=\"{}\" y=\"{}\" class=\"tc\" style=\"font-size:{:.1}px\">{}</text>", x + bw / 2.0, y + 23.0, fit(&title, bw - 12.0, 15.0), esc(&title)));
        o.push_str(&format!("<text x=\"{}\" y=\"{}\" class=\"tl\" style=\"font-size:{:.1}px\">{}</text>", x + bw / 2.0, y + 42.0, fit(&st.produces, bw - 12.0, 12.0), esc(if st.produces.is_empty() { &st.context } else { &st.produces })));
        if i == 0 {
            continue;
        }
        let labels = tchg(&st.via);
        if c > 0 {
            // 同じ行：左の箱から右の箱へ
            let x0 = x - gap;
            let my = y + bh / 2.0;
            o.push_str(&format!("<line x1=\"{x0}\" y1=\"{my}\" x2=\"{x}\" y2=\"{my}\" class=\"edge\" marker-end=\"url(#ar2)\"/>"));
            o.push_str(&format!("<text x=\"{}\" y=\"{}\" class=\"el\" style=\"font-size:12px\">{}</text>", x0 + gap / 2.0, my - 7.0, esc(&st.via)));
            for (k, l) in labels.iter().enumerate() {
                o.push_str(&format!("<text x=\"{}\" y=\"{}\" class=\"tchg\" style=\"font-size:{:.1}px\">{}</text>", x0 + gap / 2.0, y + bh + 16.0 + k as f64 * 16.0, fit(l, gap + bw - 10.0, 12.0), esc(l)));
            }
        } else {
            // 折り返し：前の行の右端の箱の下から、この行の左端の箱の上へ
            let px = 16.0 + (per - 1) as f64 * (bw + gap) + bw / 2.0;
            let py = y - row_h + bh;
            let mid = y - 14.0;
            o.push_str(&format!("<polyline points=\"{px},{py} {px},{mid} {},{mid} {},{}\" class=\"edge\" fill=\"none\" marker-end=\"url(#ar2)\"/>", x + bw / 2.0, x + bw / 2.0, y - 2.0));
            let lab = std::iter::once(st.via.clone()).chain(labels).collect::<Vec<_>>().join("　");
            o.push_str(&format!("<text x=\"{}\" y=\"{}\" class=\"el\" style=\"font-size:12px\">{}</text>", (px + x + bw / 2.0) / 2.0, mid - 5.0, esc(&lab)));
        }
    }
    o.push_str("</svg>");
    w.p(&format!("<div class=\"card\">{o}</div>"));
    // 手順ごとの説明（仕様の書き手が手順に書いた注記）
    let sn = step_notes(src);
    if sn.iter().any(|ns| !ns.is_empty()) {
        let mut li = String::new();
        for (i, st) in fl.steps.iter().enumerate() {
            let ns = sn.get(i).cloned().unwrap_or_default();
            let via = if st.via.is_empty() { String::new() } else { format!("（{} で受け取る）", esc(&st.via)) };
            let body = if ns.is_empty() { "<span class=\"dim\">説明なし</span>".to_string() } else { prose_html(&ns) };
            li.push_str(&format!("<li{}><b>{}</b>{via}<div>{body}</div></li>", w.id(&format!("{}-step-{}", fl.id, i + 1), &format!("{} 手順 {}", fl.id, i + 1)), esc(&super::ctx_label(s, &st.context))));
        }
        w.p(&format!("<h3>手順ごとの説明</h3><ol class=\"fsteps\">{li}</ol>"));
    }
    // 運ぶ値が、コンテキストを渡るたびにどの規約の姿になるか（オブジェクト図）
    w.p(&super::point::object_diagram(s, fl));
    w.h3(&format!("sec-e2e-{}", fl.id), "通しの約束（始めから終わりまで守る約束）");
    w.p(&notes_html(&src.key_notes(&["end_to_end"])));
    if fl.end_to_end.is_empty() {
        w.p("<p class=\"dim\">ありません。</p>");
    } else {
        w.p(&format!("<p class=\"note\">{}</p>", super::DRIFT_NOTE));
        w.table_head(&["ID", "約束", "許容差（認めるずれの上限）", "理由"]);
        for (i, p) in fl.end_to_end.iter().enumerate() {
            let ns = src.item_notes(&["end_to_end"], i);
            let why = w.rationale(&p.rationale, &[]);
            w.tr(&format!("e2e-{}", p.id), &format!("通しの約束 {}：{}", p.id, super::head_of(&p.statement, 30)), &[code(&p.id), format!("{}{}", txt(&p.statement), inline_notes(&ns)), esc(&super::tolerance_text(p.tolerance)), why]);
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
    for d in &ms {
        let m = &d.value;
        let text = v.files.iter().find(|(p, _)| p == &d.path).map(|(_, t)| t.as_str()).unwrap_or("");
        let src = Src::new(&d.path, text);
        w.h2(&format!("model-{}", m.context), &format!("{} の戦術設計", super::ctx_label(s, &m.context)));
        w.p(&notes_html(&src.key_notes(&["context"])));
        for (ai, a) in m.aggregates.iter().enumerate() {
            let aname = s.glossary.as_ref().and_then(|g| g.value.terms.iter().find(|t| t.code_name == a.name)).map(|t| format!("{}（{}）", t.term, a.name)).unwrap_or_else(|| a.name.clone());
            w.h3(&format!("agg-{}-{}", m.context, a.name), &format!("集約 {aname}"));
            w.p(&inline_notes(&src.item_notes(&["aggregates"], ai)));
            // 遷移と終端の状態は、書いてある集約にだけ行を足す
            let mut transitions = String::new();
            let moves: Vec<String> =
                a.commands.iter().filter(|c| !c.to.is_empty()).map(|c| format!("{}：{} → {}", code(&c.name), codes(&c.from), code(&c.to))).collect();
            if !moves.is_empty() {
                transitions.push_str(&format!("<tr><th>遷移（操作：遷移元 → 遷移先）</th><td>{}</td></tr>", moves.join("<br>")));
            }
            if !a.terminal.is_empty() {
                transitions.push_str(&format!("<tr><th>終端の状態<div class=\"dim\">そこから先へは変わらない状態</div></th><td>{}</td></tr>", a.terminal.iter().map(|x| code(x)).collect::<Vec<_>>().join("・")));
            }
            // 書いてある行だけを出す（空の行が並ぶと、読む人が何も読み取れないため）
            let mut rows = String::new();
            if !a.root.is_empty() {
                rows.push_str(&format!("<tr><th>集約ルート<div class=\"dim\">この集約の代表になるデータの名前。外からの操作は、必ずこれを通す</div></th><td>{}</td></tr>", txt(&a.root)));
            }
            let drawn = !a.states.is_empty() && a.commands.iter().any(|c| !c.to.is_empty());
            if !a.states.is_empty() && !drawn {
                rows.push_str(&format!("<tr><th>状態</th><td>{}</td></tr>", a.states.iter().map(|x| code(x)).collect::<Vec<_>>().join("・")));
            }
            // 出来事を出す操作があるときだけ、操作 → 出来事の行を出す（全部が「―」の行は何も伝えない）
            if a.commands.iter().any(|c| !c.emits.is_empty()) {
                rows.push_str(&format!("<tr><th>操作 → 出来事<div class=\"dim\">操作をしたときに、ほかの処理へ知らせること</div></th><td>{}</td></tr>", a.commands.iter().filter(|c| !c.emits.is_empty()).map(|c| format!("{} → {}", code(&c.name), codes(&c.emits))).collect::<Vec<_>>().join("<br>")));
            }
            if !drawn {
                rows.push_str(&transitions);
            }
            // 状態の移り変わりの図（状態と遷移があるとき。図に描いた状態・遷移・終端は、表には出さない）
            if !a.states.is_empty() && a.commands.iter().any(|c| !c.to.is_empty()) {
                w.p(&state_svg(s, a));
            }
            w.p(&if rows.is_empty() { "<p class=\"dim\">この集約は、ルール（不変条件）だけを書いています（集約ルート・状態・操作は書いていません）。</p>".to_string() } else { format!("<table class=\"kv\">{rows}</table>") });
            if !a.invariants.is_empty() {
                w.table_head(&["不変条件", "ルール", "理由"]);
                for (ii, inv) in a.invariants.iter().enumerate() {
                    let p = ai.to_string();
                    let ns = src.item_notes(&["aggregates", &p, "invariants"], ii);
                    let why = w.rationale(&inv.rationale, &inv.basis);
                    w.tr(&format!("inv-{}", inv.id), &format!("不変条件 {}：{}", inv.id, super::head_of(&inv.statement, 30)), &[code(&inv.id), format!("{}{}", txt(&inv.statement), inline_notes(&ns)), why]);
                }
                w.table_end();
            }
        }
        if !m.events.is_empty() {
            w.h3(&format!("sec-ev-{}", m.context), "出来事（イベント）");
            w.table_head(&["名前", "バージョン", "公開", "項目"]);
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
                let why = w.rationale(&p.rationale, &p.basis);
                w.tr(&format!("pol-{}", p.id), &format!("方針 {} {}", p.id, p.name), &[code(&p.id), esc(&p.name), format!("{}{}", txt(&p.statement), inline_notes(&ns)), order, why]);
            }
            w.table_end();
        }
    }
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
    // 比べる意味があるのは、2 つ以上のコンテキストにある値だけ
    let shared: BTreeSet<String> = rows.iter().filter(|r| rows.iter().filter(|x| x.0 == r.0).count() >= 2).map(|r| r.0.clone()).collect();
    rows.retain(|r| shared.contains(&r.0));
    if !rows.is_empty() {
        rows.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let differs = |name: &str, k: &str, val: &str| rows.iter().filter(|r| r.0 == name).any(|r| r.2.get(k).map(String::as_str).unwrap_or("") != val);
        let differ_names: BTreeSet<String> = rows.iter().filter(|r| keys.iter().any(|k| differs(&r.0, k, r.2.get(k).map(String::as_str).unwrap_or("")))).map(|r| r.0.clone()).collect();
        w.h2("sec-vo-compare", "値の規約の比較");
        w.p("<p class=\"lead2\">値オブジェクトは、業務の値の型（金額・パス・名前など）で、書き方の規約（形式・ハッシュの求め方など）を持ちます。コンテキストをまたいで渡す値の規約が、コンテキストごとに一致しているかを見ます。</p>");
        if differ_names.is_empty() {
            w.p(&format!(
                "<p>2 つ以上のコンテキストにある値 {} 個は、どのコンテキストでも規約が同じです（やり取りで変換しません）。</p><details><summary>値の一覧を開く</summary>",
                shared.len()
            ));
        } else {
            w.p(&format!(
                "<p class=\"lead2\">2 つ以上のコンテキストにある値 {} 個のうち、コンテキストによって規約が違う {} 個を並べます。違うセルに色を付けています。ほかの値は、どのコンテキストでも規約が同じです。</p>",
                shared.len(),
                differ_names.len()
            ));
        }
        let mut cols = vec!["値オブジェクト", "コンテキスト"];
        cols.extend(keys.iter().map(|k| k.as_str()));
        w.table_head(&cols);
        for (name, ctx, conv) in rows.iter().filter(|r| differ_names.is_empty() || differ_names.contains(&r.0)) {
            let mut cells = vec![format!("<b>{}</b>", esc(name)), esc(ctx)];
            for k in &keys {
                let val = conv.get(k).cloned().unwrap_or_default();
                cells.push(if differs(name, k, &val) { format!("<span class=\"chg\">{}</span>", or_dash(&val)) } else { or_dash(&val) });
            }
            w.tr(&format!("vo-{ctx}-{name}"), &format!("値 {name}（{ctx}）"), &cells);
        }
        w.table_end();
        if differ_names.is_empty() {
            w.p("</details>");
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
    w.h2("sec-polestars", "手本コード（真似てよいコード）");
    w.table_head(&["型", "コード"]);
    for (i, p) in d.value.polestars.iter().enumerate() {
        w.tr(&format!("polestar-{}", i + 1), &format!("手本コード {}", p.pattern), &[esc(&p.pattern), code(&p.path)]);
    }
    w.table_end();
}

// ---------------------------------------------------------------- 機能仕様・変更要求

fn feature(w: &mut W, f: &crate::spec::Feature, src: &Src) {
    if w.results.is_some() {
        return feature_verified(w, f);
    }
    w.h2(&format!("feat-{}", f.id), &format!("機能仕様 {}：{}", f.id, f.title));
    let a = w.id(&format!("why-{}", f.id), &format!("{} の目的", f.id));
    w.p(&format!(
        "<div class=\"why\"{a}><div class=\"whyh\">この機能の目的（何のための機能か）</div>{}</div>",
        if f.purpose.trim().is_empty() { "<p class=\"whymiss\">書かれていません（機能仕様の purpose）。誰の、どんな困りごとを解く機能かが残らないと、将来この機能を残すべきかを判断できません。</p>".to_string() } else { format!("<p>{}</p>", txt(&f.purpose)) }
    ));
    w.p(&notes_html(&src.key_notes(&["requirements"])));
    for (i, r) in f.requirements.iter().enumerate() {
        w.h3_labeled(&format!("req-{}", r.id), &format!("要求 {}", r.id), &format!("要求 {}：{}", r.id, super::head_of(&r.ears, 30)));
        w.p(&inline_notes(&src.item_notes(&["requirements"], i)));
        let touches = match &r.touches {
            Some(t) => format!("コンテキスト {}　要素 {}　流れ {}", or_dash(&t.context), codes(&t.elements), codes(&t.flows)),
            None => "―".into(),
        };
        let why = w.rationale(&r.rationale, &r.basis);
        w.p(&format!("<table class=\"kv\"><tr><th>要求</th><td>{}</td></tr><tr><th>理由</th><td>{why}</td></tr><tr><th>関わるもの</th><td>{touches}</td></tr></table>", txt(&r.ears)));
        let acs: Vec<&crate::spec::Acceptance> = f.acceptance.iter().filter(|a| a.requirement == r.id).collect();
        if !acs.is_empty() {
            // 受入基準は「どうあるべきか」（期待する結果）を書く。実際にどうなったかは、実装と検証の全文に出す
            w.table_head(&["受入基準", "前提", "操作", "期待する結果（どうあるべきか）"]);
            for a in acs {
                let cells = vec![code(&a.id), txt(&a.given), txt(&a.when), txt(&a.then)];
                w.tr(&format!("ac-{}", a.id), &format!("受入基準 {}：{}", a.id, super::head_of(&a.then, 30)), &cells);
            }
            w.table_end();
        }
    }
    let orphan: Vec<&crate::spec::Acceptance> = f.acceptance.iter().filter(|a| !f.requirements.iter().any(|r| r.id == a.requirement)).collect();
    if !orphan.is_empty() {
        w.h3(&format!("sec-ac-other-{}", f.id), "要求の無い受入基準");
        w.table_head(&["受入基準", "要求", "前提", "操作", "期待する結果（どうあるべきか）"]);
        for a in orphan {
            w.tr(&format!("ac-{}", a.id), &format!("受入基準 {}", a.id), &[code(&a.id), code(&a.requirement), txt(&a.given), txt(&a.when), txt(&a.then)]);
        }
        w.table_end();
    }
}

/// 今のコミットの受領証が無いときの断り書き（どの時点の結果を見せているか）。
fn old_receipt_note(w: &W) -> String {
    match &w.receipt {
        None => "<p class=\"warnbox\">テストの受領証がまだありません。sdh attest でテストを実行すると、「実際の結果」に、テストが確認した値が出ます。</p>".into(),
        Some(r) if w.old_receipt => format!(
            "<p class=\"warnbox\">今のコミットでは、まだテストの記録（受領証）を作っていません。下の「実際の結果」は、いちばん新しい受領証（コミット {}・{}）のものです。その後に変えた仕様やコードの結果ではありません。</p>",
            code(&r.commit.chars().take(12).collect::<String>()),
            esc(&r.at.chars().take(16).collect::<String>())
        ),
        Some(r) if r.dirty => "<p class=\"warnbox\">この受領証は、コミットしていない変更がある状態で作られています。下の結果が、今のコードのものとは限りません。</p>".into(),
        _ => String::new(),
    }
}

/// テストが出力した実際の値を、読みやすい形にする。テストのファイル名と行（x_test.go:12:）と「実際:」の書き出しを除き、同じ行は 1 回だけ出す。
fn actual_html(e: &str) -> String {
    static HEAD: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"^\s*(?:\S+\.\w+:\d+:\s*)?(?:実際[:：]\s*)?").expect("正規表現"));
    let mut seen: Vec<String> = vec![];
    for l in e.lines() {
        let t = HEAD.replace(l, "").trim_end().to_string();
        if !t.is_empty() && !seen.contains(&t) {
            seen.push(t);
        }
    }
    format!("<pre class=\"verb vact\">{}</pre>", esc(&seen.join("\n")))
}

/// 実装と検証の全文の、機能仕様 1 つ分。要求の理由などは機能仕様の全文に任せ、受入基準ごとに
/// 「どうあるべきか（期待する結果）」と「実際にどうなったか（テストの記録）」と「判定と根拠（テストとそのコード）」を並べる。
fn feature_verified(w: &mut W, f: &crate::spec::Feature) {
    w.h2(&format!("feat-{}", f.id), &format!("機能仕様 {}：{} の検証", f.id, f.title));
    let have = w.receipt.is_some();
    let rc = w.receipt.clone().unwrap_or_default();
    w.p(&format!(
        "<p class=\"lead2\">目的・要求の理由・関わるものは、<a href=\"{}\">機能仕様の全文</a>にあります。ここには、受入基準ごとに、期待する結果と、テストが記録した実際の結果と、合格と判定した根拠を並べます。</p>",
        detail_href("feature", &f.id, "")
    ));
    w.p(&old_receipt_note(w));
    if have {
        w.p(&format!(
            "<p class=\"facts\">受領証：コミット <code>{}</code>{}・{}・環境 {}・コマンド <code class=\"wrap\">{}</code></p>",
            esc(&rc.commit.chars().take(12).collect::<String>()),
            if rc.dirty { "（コミットしていない変更あり）" } else { "" },
            esc(&rc.at),
            or_dash(&rc.env),
            esc(&super::head_of(&rc.command.join(" "), 160))
        ));
    }
    let mut groups: Vec<(String, String, Vec<&crate::spec::Acceptance>)> = f.requirements.iter().map(|r| (r.id.clone(), r.ears.clone(), f.acceptance.iter().filter(|a| a.requirement == r.id).collect())).collect();
    let orphan: Vec<&crate::spec::Acceptance> = f.acceptance.iter().filter(|a| !f.requirements.iter().any(|r| r.id == a.requirement)).collect();
    if !orphan.is_empty() {
        groups.push((String::new(), String::new(), orphan));
    }
    for (rid, ears, acs) in groups {
        if rid.is_empty() {
            w.h3(&format!("sec-ac-other-{}", f.id), "要求の無い受入基準");
        } else {
            w.h3_labeled(&format!("req-{rid}"), &format!("要求 {rid}"), &format!("要求 {rid}：{}", super::head_of(&ears, 30)));
            w.p(&format!("<p class=\"vreq\">{}</p>", txt(&ears)));
        }
        if acs.is_empty() {
            continue;
        }
        w.table_head(&["受入基準", "前提と操作", "期待する結果（どうあるべきか）", "実際の結果（テストの記録）", "判定と根拠"]);
        for a in acs {
            let res = w.results.as_ref().and_then(|r| r.get(&a.id)).map(String::as_str).unwrap_or("").to_string();
            let tests = rc.tests_of(&a.id);
            // 実際の結果：テストが出力した、確かめた値
            let mut actual = String::new();
            for (n, _) in &tests {
                if let Some(e) = rc.evidence.get(n) {
                    actual.push_str(&actual_html(e));
                }
            }
            if actual.is_empty() {
                actual = if !have {
                    "<div class=\"whymiss\">まだテストを実行していません。</div>".into()
                } else if tests.is_empty() && w.old_receipt {
                    "<div class=\"whymiss\">この受領証には、この受入基準のテストの結果がありません（受領証の後に追加したか、テストに結び付いていません）。</div>".into()
                } else if tests.is_empty() {
                    "<div class=\"whymiss\">結び付くテストがありません。</div>".into()
                } else {
                    "<div class=\"whymiss\">テストが、確認した実際の値を出力していません。合格の根拠を辿れません（テストの中で、実際の値を出力する）。</div>".into()
                };
            }
            // 判定と根拠：テストの名前と結果、テストのコード
            let mut why = result_badge(&res);
            if tests.is_empty() {
                why.push_str("<div class=\"dim\">結び付くテストが受領証にありません（根拠を辿れない）</div>");
            }
            for (n, st) in &tests {
                why.push_str(&format!("<div class=\"vtest\">{} <code class=\"wrap\">{}</code></div>", result_mark(st), esc(n)));
                if let Some(file) = rc.sources.get(n) {
                    match test_excerpt(&w.root, file, n) {
                        Some((line, body)) => why.push_str(&format!("<details class=\"vcode\"><summary>テストのコード（{}:{line}）</summary><pre class=\"verb\">{}</pre></details>", esc(file), esc(&body))),
                        None => why.push_str(&format!("<div class=\"dim\">テストのファイル：<code class=\"wrap\">{}</code></div>", esc(file))),
                    }
                }
            }
            let cells = vec![code(&a.id), format!("{}<div class=\"vwhen\"><b>操作</b>：{}</div>", txt(&a.given), txt(&a.when)), txt(&a.then), actual, why];
            w.tr(&format!("ac-{}", a.id), &format!("受入基準 {}：{}", a.id, super::head_of(&a.then, 30)), &cells);
        }
        w.table_end();
    }
}

/// ファイル（リポジトリの根からの相対）が属するコンテキスト（検査範囲の code.contexts で決める。無ければ空）。
pub(super) fn ctx_of_file(s: &Spec, file: &str) -> String {
    s.field
        .as_ref()
        .and_then(|f| f.value.code.as_ref())
        .and_then(|c| c.contexts.iter().find(|x| crate::telescope::match_path(&x.r#match, file)))
        .map(|x| x.context.clone())
        .unwrap_or_default()
}

/// 受入基準のうち、合格の根拠（テストが出力した実際の値）が受領証にあるものの数と、全体の数。
pub(super) fn evidence_count(s: &Spec, rc: &crate::attest::Receipt) -> (usize, usize) {
    let acs: Vec<&str> = s.features.iter().flat_map(|d| d.value.acceptance.iter().map(|a| a.id.as_str())).collect();
    let with = acs.iter().filter(|ac| rc.has_evidence(ac)).count();
    (with, acs.len())
}

fn pct_of(a: u64, b: u64) -> f64 {
    if b == 0 { 0.0 } else { a as f64 * 100.0 / b as f64 }
}

/// 品質の指標の全文：合格の根拠の有無、カバレッジ（コンテキストごと・ファイルごと）、静的解析の指摘（すべて）。
fn quality_full(w: &mut W, s: &Spec) {
    let Some(rc) = w.receipt.clone() else {
        w.p("<p class=\"whymiss\">テストの受領証がありません（sdh attest）。</p>");
        return;
    };
    w.p(&old_receipt_note(w));
    w.h2("q-evidence", "合格の根拠（テストが記録した実際の値）");
    let (with, all) = evidence_count(s, &rc);
    w.p(&format!("<p>受入基準 {all} 件のうち、テストが確認した実際の値を出力し、受領証に残っているものは <b>{with} 件</b>です。{}</p>", if with < all { "残りは、合格・不合格の結果だけで、何を確認して合格としたかを辿れません。" } else { "" }));
    w.h2("q-coverage", "カバレッジ（テストで実行されたコードの割合）");
    match &rc.coverage {
        None => w.p("<p class=\"whymiss\">カバレッジを記録していません。sdh attest に --coverage でカバレッジのファイルを渡すと、ここに出ます。</p>"),
        Some(c) => {
            let (a, b) = c.total();
            let unit = if c.unit == "statements" { "文" } else { "行" };
            w.p(&format!("<p>全体：<b>{:.1}%</b>（{a} / {b} {unit}。読んだ形 {}）</p>", pct_of(a, b), esc(&c.format)));
            let mut by: BTreeMap<String, (u64, u64)> = BTreeMap::new();
            for (f, (x, y)) in &c.files {
                let e = by.entry(ctx_of_file(s, f)).or_default();
                e.0 += x;
                e.1 += y;
            }
            w.h3("q-coverage-ctx", "コンテキストごと");
            w.table_head(&["コンテキスト", "割合", "実行された数 / 全体"]);
            for (cx, (x, y)) in &by {
                let name = if cx.is_empty() { "（どのコンテキストにも割り当てていないファイル）".to_string() } else { super::ctx_label(s, cx) };
                w.tr(&format!("q-cov-{}", if cx.is_empty() { "none" } else { cx }), &format!("カバレッジ {name}"), &[esc(&name), format!("{:.1}%", pct_of(*x, *y)), format!("{x} / {y}")]);
            }
            w.table_end();
            w.h3("q-coverage-files", "ファイルごと（割合の低い順）");
            let mut fs: Vec<(&String, &(u64, u64))> = c.files.iter().collect();
            fs.sort_by(|a, b| pct_of(a.1.0, a.1.1).partial_cmp(&pct_of(b.1.0, b.1.1)).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(b.0)));
            w.table_head(&["ファイル", "コンテキスト", "割合", "実行された数 / 全体"]);
            for (i, (f, (x, y))) in fs.iter().enumerate() {
                let cx = ctx_of_file(s, f);
                w.tr(&format!("q-file-{}", i + 1), &format!("カバレッジ {f}"), &[code(f), if cx.is_empty() { "―".into() } else { esc(&super::ctx_label(s, &cx)) }, format!("{:.1}%", pct_of(*x, *y)), format!("{x} / {y}")]);
            }
            w.table_end();
        }
    }
    w.h2("q-lint", "静的解析（コードを動かさずに読んで見つけた問題）");
    match &rc.lint {
        None => w.p("<p class=\"whymiss\">静的解析を記録していません。sdh attest に --lint で静的解析の結果のファイルを渡すと、ここに出ます。</p>"),
        Some(l) => {
            let n = |lv: &str| l.findings.iter().filter(|f| f.level == lv).count();
            w.p(&format!("<p>実行したツール：{}。指摘 <b>{} 件</b>（error {}・warning {}・note {}）。</p>", esc(&l.tools.join("・")), l.findings.len(), n("error"), n("warning"), n("note")));
            if !l.findings.is_empty() {
                w.table_head(&["重大度", "場所", "コンテキスト", "規則", "指摘"]);
                let mut fs = l.findings.clone();
                let rank = |lv: &str| match lv {
                    "error" => 0,
                    "warning" => 1,
                    _ => 2,
                };
                fs.sort_by(|a, b| rank(&a.level).cmp(&rank(&b.level)).then(a.file.cmp(&b.file)).then(a.line.cmp(&b.line)));
                for (i, f) in fs.iter().enumerate() {
                    let cx = ctx_of_file(s, &f.file);
                    w.tr(&format!("q-lint-{}", i + 1), &format!("静的解析の指摘 {}", i + 1), &[esc(&f.level), code(&format!("{}:{}", f.file, f.line)), if cx.is_empty() { "―".into() } else { esc(&super::ctx_label(s, &cx)) }, format!("{} <span class=\"dim\">{}</span>", code(&f.rule), esc(&f.tool)), esc(&f.message)]);
                }
                w.table_end();
            }
        }
    }
}

/// テストの関数のコード（ファイルの中で名前を探し、括弧の対応か字下げで関数の終わりまで。長いときは 60 行まで）。
/// 返すのは、始まりの行の番号と、コード。
fn test_excerpt(root: &std::path::Path, file: &str, name: &str) -> Option<(usize, String)> {
    let text = std::fs::read_to_string(root.join(file)).ok()?;
    let short = name.rsplit(['#', '/']).next().unwrap_or(name);
    let short = short.rsplit("::").next().unwrap_or(short);
    let lines: Vec<&str> = text.lines().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let start = lines.iter().position(|l| {
        l.match_indices(short).any(|(i, _)| {
            let before = l[..i].chars().last().is_none_or(|c| !is_word(c));
            let after = l[i + short.len()..].chars().next().is_none_or(|c| !is_word(c));
            before && after && (l.contains("func ") || l.contains("fn ") || l.contains("def ") || l.contains("void ") || l.contains("it(") || l.contains("test(") || l.contains("@Test") || l.trim_start().starts_with("public "))
        })
    })?;
    let mut out = vec![];
    if lines[start].trim_end().ends_with(':') && lines[start].trim_start().starts_with("def ") {
        // Python：字下げが戻るまで
        let ind = lines[start].len() - lines[start].trim_start().len();
        out.push(lines[start]);
        for l in &lines[start + 1..] {
            if !l.trim().is_empty() && l.len() - l.trim_start().len() <= ind {
                break;
            }
            out.push(l);
        }
    } else {
        let mut depth = 0i32;
        let mut opened = false;
        for l in &lines[start..] {
            out.push(l);
            for c in l.chars() {
                match c {
                    '{' => {
                        depth += 1;
                        opened = true;
                    }
                    '}' => depth -= 1,
                    _ => {}
                }
            }
            if opened && depth <= 0 {
                break;
            }
        }
    }
    let n = out.len();
    let mut body = out.into_iter().take(60).collect::<Vec<_>>().join("\n");
    if n > 60 {
        body.push_str(&format!("\n…（ほか {} 行）", n - 60));
    }
    Some((start + 1, body))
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

// ---------------------------------------------------------------- 実装と検証（検証の結果）

/// 受入基準の結果の印。
fn result_mark(st: &str) -> &'static str {
    match st {
        "pass" => "<span class=\"mk ok\" title=\"合格\">✓</span>",
        "fail" => "<span class=\"mk ng\" title=\"不合格\">×</span>",
        _ => "<span class=\"mk na\" title=\"実行なし\">－</span>",
    }
}

/// 集約の状態の移り変わりの図。状態を左から並べ、遷移を矢印で結び、操作の名前を添える。終端の状態は二重の枠にする。
fn state_svg(s: &Spec, a: &crate::spec::Aggregate) -> String {
    let n = a.states.len();
    let (bw, bh, gap) = (130.0_f64, 40.0_f64, 70.0_f64);
    let moves: Vec<(usize, usize, String)> = a
        .commands
        .iter()
        .filter(|c| !c.to.is_empty())
        .flat_map(|c| {
            let to = a.states.iter().position(|x| x == &c.to);
            let froms: Vec<usize> = if c.from.is_empty() { vec![usize::MAX] } else { c.from.iter().filter_map(|f| a.states.iter().position(|x| x == f)).collect() };
            froms.into_iter().filter_map(move |f| to.map(|t| (f, t, c.name.clone())))
        })
        .collect();
    let lanes = moves.len().max(1);
    let w = 40.0 + n as f64 * bw + (n as f64 - 1.0) * gap + 40.0;
    let top = 30.0 + 26.0 * lanes as f64;
    let h = top + bh + 20.0 + 26.0 * lanes as f64;
    let x_of = |i: usize| 40.0 + i as f64 * (bw + gap);
    let mut o = format!("<svg viewBox=\"0 0 {w} {h}\" class=\"fig\" style=\"max-width:calc({w}px * 1.25)\" role=\"img\" aria-label=\"状態の移り変わり\"><defs><marker id=\"as\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0L10,5L0,10z\" class=\"arh\"/></marker></defs>");
    for (k, (f, t, name)) in moves.iter().enumerate() {
        let (tx, ty) = (x_of(*t) + bw / 2.0, top);
        if *f == usize::MAX {
            // 作る操作：左上から入る
            o.push_str(&format!("<path data-mv=\"{k}\" d=\"M{:.1},{:.1} L{tx:.1},{ty:.1}\" fill=\"none\" class=\"edge\" marker-end=\"url(#as)\"/><text x=\"{:.1}\" y=\"{:.1}\" class=\"el\">{}</text>", tx - 40.0, 12.0, tx - 40.0, 10.0, esc(name)));
            continue;
        }
        let fx = x_of(*f) + bw / 2.0;
        // 右へ進む遷移は上を、左へ戻る遷移と同じ状態への遷移は下を通す
        let (y0, lift) = if t > f { (top, -(22.0 + 26.0 * k as f64)) } else { (top + bh, 22.0 + 26.0 * k as f64) };
        let (x0, x1) = if t == f { (fx - 20.0, fx + 20.0) } else { (fx, tx) };
        o.push_str(&format!(
            "<path data-mv=\"{k}\" d=\"M{x0:.1},{y0:.1} C{x0:.1},{:.1} {x1:.1},{:.1} {x1:.1},{y0:.1}\" fill=\"none\" class=\"edge\" marker-end=\"url(#as)\"/><text x=\"{:.1}\" y=\"{:.1}\" class=\"el\">{}</text>",
            y0 + lift,
            y0 + lift,
            (x0 + x1) / 2.0,
            y0 + lift * 0.75 - 3.0,
            esc(name)
        ));
    }
    for (i, st) in a.states.iter().enumerate() {
        let x = x_of(i);
        let term = a.terminal.contains(st);
        o.push_str(&format!("<g data-st=\"{}\"><rect x=\"{x}\" y=\"{top}\" width=\"{bw}\" height=\"{bh}\" rx=\"20\" class=\"ctx\"/>", esc(st)));
        if term {
            o.push_str(&format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"16\" class=\"ctx\"/>", x + 4.0, top + 4.0, bw - 8.0, bh - 8.0));
        }
        o.push_str(&format!("<text x=\"{}\" y=\"{}\" class=\"tc\" style=\"font-size:{:.1}px\">{}</text></g>", x + bw / 2.0, top + bh / 2.0 + 5.0, fit(st, bw - 16.0, 14.0), esc(st)));
    }
    o.push_str("</svg>");
    // 触って動かす：状態の位置と操作を JSON にして、操作のボタンで玉を移す
    let pos: Vec<String> = a.states.iter().enumerate().map(|(i, st)| format!("{}:[{:.1},{:.1}]", json_str(st), x_of(i) + bw / 2.0, top - 12.0)).collect();
    let mv: Vec<String> = moves.iter().enumerate().filter(|(_, (f, _, _))| *f != usize::MAX).map(|(k, (f, t, name))| format!("[{},{},{},{k},{}]", json_str(&a.states[*f]), json_str(&a.states[*t]), json_str(name), super::interact::say_json(s, &format!("{name}を実行しました。状態は、{}になりました。{}", a.states[*t], if a.terminal.contains(&a.states[*t]) { "これは終端の状態で、ここから先へは移りません。" } else { "" })))).collect();
    let start = moves.iter().find(|(f, _, _)| *f == usize::MAX).map(|(_, t, _)| a.states[*t].clone()).unwrap_or_else(|| a.states.first().cloned().unwrap_or_default());
    let term: Vec<String> = a.terminal.iter().map(|x| json_str(x)).collect();
    let states: Vec<String> = a.states.iter().map(|x| json_str(x)).collect();
    let tail = format!(
        "<script type=\"application/json\" class=\"istate\">{{\"pos\":{{{}}},\"moves\":[{}],\"start\":{},\"term\":[{}],\"states\":[{}]}}</script>",
        pos.join(","),
        mv.join(","),
        json_str(&start),
        term.join(","),
        states.join(",")
    );
    super::interact::render(super::interact::Fig {
        layers: vec![],
        bar: String::new(),
        stage: o,
        hint: String::new(),
        tpls: vec![],
        tail,
        caption: "状態の移り変わり。矢印は操作で、二重の枠は終端の状態（そこから先へは移らない）。右の枠の操作のボタンを押すと、その操作を実行したときの状態の変化を、マーカーの移動で示します。".into(),
        attrs: " data-g=\"state\"".into(),
    })
}

fn result_badge(r: &str) -> String {
    let cls = match r {
        "pass" => "ok",
        "fail" => "ng",
        _ => "na",
    };
    format!("<span class=\"res {cls}\">{}</span>", super::result_label(r))
}

/// 検証の結果（テストの受領証と AI レビューの記録）。sdh attest・sdh review が残した記録から、機械的に起こす。
fn verify_section(w: &mut W, s: &Spec, v: &View, vi: &super::VerifyInfo) {
    w.h2("verify-receipt", "検証の結果（テストの受領証）");
    w.p("<p class=\"lead2\">受領証は、sdh attest がテストを実行した結果を、受入基準ごとの合否として記録したものです。下の表は、受領証から sdh コマンドが機械的に作りました。機能仕様ごとの件数は<a href=\"/s/verify\">実装と検証の概要</a>に、受入基準ごとの合否は全文の表の「判定と根拠」の列にあります。</p>");
    let Some(r) = &vi.receipt else {
        w.p(&format!("<p class=\"warnbox\">受領証がありません：{}</p>", esc(&vi.missing)));
        verify_review(w, vi);
        return;
    };
    let acs = super::all_acceptance(s);
    let res = |ac: &str| r.results.get(ac).map(String::as_str).unwrap_or("");
    let count = |pred: &dyn Fn(&str) -> bool| acs.iter().filter(|(_, a)| pred(res(a))).count();
    let (pass, fail, not_run) = (count(&|x| x == "pass"), count(&|x| x == "fail"), count(&|x| x == "not_run"));
    let none = acs.len() - pass - fail - not_run;
    let short = |c: &str| c.chars().take(12).collect::<String>();
    let same = if vi.commit == vi.head {
        "今のコミットと同じ".to_string()
    } else {
        // 後のコミットが、受領証・審査・承認などの記録だけを足したものかを、人が確かめられるように並べる
        let rows: String = vi
            .later
            .iter()
            .map(|(id, subj, files)| format!("<li>{} {}：{}</li>", code(id), esc(subj), if files.is_empty() { "―".into() } else { files.iter().map(|f| code(f)).collect::<Vec<_>>().join(" ") }))
            .collect();
        format!("今のコミット {} より前。その後のコミット（記録だけを追加したもの）：<ul class=\"later\">{rows}</ul>", code(&short(&vi.head)))
    };
    if let Some(i) = v.questions.iter().position(|q| matches!(q.rule, "V6" | "V2" | "V5")) {
        w.p(&format!("<p class=\"warnbox\">注意：下の合否には、確認が要る所があります（<a href=\"#q-{}\">決めること {}</a>）。</p>", i + 1, i + 1));
    }
    w.p(&format!(
        "<table class=\"kv\"><tr><th>合否</th><td><b>{} 件の受入基準のうち、合格 {pass} 件</b>　不合格 {fail} 件　未実行 {not_run} 件　結果なし {none} 件</td></tr>\
<tr><th>テストしたコミット</th><td>{}　{same}</td></tr><tr><th>コミットしていない変更</th><td>{}</td></tr><tr><th>実行した日時</th><td>{}</td></tr>\
<tr><th>テストのコマンド</th><td>{}</td></tr><tr><th>結果の読み方</th><td>{}</td></tr>\
<tr><th>動かした環境</th><td>{}</td></tr></table>",
        acs.len(),
        code(&short(&vi.commit)),
        if r.dirty { "<span class=\"res ng\">あり（どのコードでテストしたかが定まらない）</span>" } else { "なし" },
        or_dash(&r.at),
        if r.command.is_empty() { "―".into() } else { format!("<code class=\"wrap\">{}</code>", esc(&r.command.join(" "))) },
        or_dash(&r.reader),
        match vi.receipt.as_ref().map(|r| r.env.as_str()).unwrap_or("") {
            "" => "受領証には記録がありません（sdh 0.4.0 より前の受領証。どの OS で動かしたかは、テストのコマンドと書いた人に確認する）".to_string(),
            e => format!("{}（sdh attest を動かした所。読み込んだ結果のファイルは、別の所で作られたことがある）", esc(e)),
        }
    ));
    // 機能仕様ごとの合否は、要約の表の「テスト合格」の列に出す（同じ表を 2 度出さない）
    let bad: Vec<String> = acs.iter().filter(|(_, a)| res(a) != "pass").map(|(fid, a)| format!("<li><a href=\"{}\">{}</a>：{}</li>", detail_href(&v.bundle, fid, &format!("ac-{a}")), esc(a), super::result_label(res(a)))).collect();
    // 合格の根拠：受入基準ごとに、結び付くテストが受領証にあるか
    let linked: Vec<&(String, String)> = acs.iter().filter(|(_, a)| !r.tests_of(a).is_empty()).collect();
    let unlinked: Vec<String> = acs.iter().filter(|(_, a)| res(a) == "pass" && r.tests_of(a).is_empty()).map(|(fid, a)| format!("<li><a href=\"{}\">{}</a></li>", detail_href(&v.bundle, fid, &format!("ac-{a}")), esc(a))).collect();
    w.h3("verify-evidence", "合格の根拠（どのテストで確認したか）");
    w.p(&format!(
        "<p>受領証 <code>.sdh/attest/{}.json</code> に、テスト {} 件の名前と結果が記録されています。受入基準 {} 件のうち、<b>結び付くテストがあるもの {} 件</b>（受入基準の ID を、テストの名前かコメントに書く。例：<code>{}</code>）。受入基準ごとのテストの名前と結果は、機能仕様ごとの全文の受入基準の表の「判定と根拠」の欄にあります。</p>",
        esc(&r.commit),
        r.tests.len(),
        acs.len(),
        linked.len(),
        acs.iter().find_map(|(_, a)| r.tests_of(a).into_iter().next()).map(|(n, _)| esc(&n)).unwrap_or_else(|| "―".into())
    ));
    if v.questions.iter().any(|q| q.rule == "V6") {
        w.p("<p class=\"warnbox\">ただし、テストのコマンドは別の所で作った結果のファイルも読み込んでいます。受領証は、どのテストの結果がそのファイルから来たかを区別していません（その分は、この受領証を作ったときに動かしたテストとは限らない）。</p>");
    }
    w.p(&format!(
        "<p class=\"lead2\">テストが確認した実際の値を出力し、受領証に残っている受入基準は {} 件です（実際の値は、上の表の「実際の結果」の欄にあります）。</p>",
        acs.iter().filter(|(_, a)| r.has_evidence(a)).count()
    ));
    if unlinked.is_empty() {
        w.p("<p>合格した受入基準は、どれも結び付くテストがあります。</p>");
    } else {
        w.p(&format!("<p class=\"warnbox\">合格なのに、結び付くテストが受領証に無い受入基準が {} 件あります（合格の根拠を辿れない）：</p><ul>{}</ul>", unlinked.len(), unlinked.concat()));
    }
    w.h3("verify-notpass", &format!("合格していない受入基準（{} 件）", bad.len()));
    w.p(&if bad.is_empty() { "<p>ありません。すべての受入基準が合格しています。</p>".to_string() } else { format!("<ul>{}</ul>", bad.concat()) });
    verify_review(w, vi);
}

fn verify_review(w: &mut W, vi: &super::VerifyInfo) {
    w.h2("verify-review", "AI レビューの記録");
    w.p("<p class=\"lead2\">AI レビュアー（書いた AI とは別の AI）が、仕様とコードの食い違いなどを探した記録です。直した指摘は、内容が変わってレビューし直すので記録に残りません。残るのは、直さずに残した指摘です。</p>");
    let Some(rv) = &vi.review else {
        w.p("<p class=\"dim\">記録がありません（sdh review で残します）。</p>");
        return;
    };
    let names: Vec<&str> = rv.reviews.iter().map(|r| r.reviewer.as_str()).collect();
    let left: usize = rv.reviews.iter().map(|r| r.findings.len()).sum();
    w.p(&format!(
        "<table class=\"kv\"><tr><th>レビューの回数</th><td>{} 回目（前の回で直した指摘は、直したので記録に残っていない）</td></tr><tr><th>日時</th><td>{}</td></tr><tr><th>レビュアー</th><td>{}</td></tr><tr><th>直さずに残した指摘</th><td>{left} 件（うち、直すか直さないかをまだ決めていないもの {} 件）</td></tr></table>",
        rv.round,
        or_dash(&rv.at),
        if names.is_empty() { "―".into() } else { esc(&names.join("、")) },
        rv.open()
    ));
    if left > 0 {
        w.table_head(&["レビュアー", "指摘", "対処", "直さない理由"]);
        let mut n = 0;
        for r in &rv.reviews {
            for f in &r.findings {
                n += 1;
                let at = if f.at.is_empty() { String::new() } else { format!("<div class=\"dim\">{}</div>", esc(&f.at)) };
                w.tr(&format!("verify-finding-{n}"), &format!("残した指摘 {n}"), &[esc(&r.reviewer), format!("{}{at}", txt(&f.summary)), esc(super::resolution_label(&f.resolution)), or_dash(&f.reason)]);
            }
        }
        w.table_end();
    }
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
        // 名前の下に声の元を出す（どの名前がどの声かを、クレジットと結び付けられるように）
        let voice = v.credit.split_once(':').map(|(_, x)| x).unwrap_or(&v.credit);
        let vl = if voice.is_empty() { String::new() } else { format!("<div class=\"pl-vc\">声：{}</div>", esc(voice)) };
        // 名前だけでは誰か分からないので、役（解説の話し手であること）を添える
        let role = match i {
            0 => "解説の説明役",
            1 => "解説の聞き役",
            _ => "解説の話し手",
        };
        let cast = format!("<div class=\"pl-cast c{}\" data-w=\"{}\">{face}<div class=\"pl-nm\">{}</div><div class=\"pl-vc\">{role}</div>{vl}</div>", i % 4, esc(k), esc(&v.name));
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
// 要判断事項の一覧（全工程）で、工程ごとの台本に切り替える
window.sdhPlayer={reset:()=>{clearTimeout(timer);au.pause();i=-1;playing=false;paused=false;$('pl-pause').textContent='一時停止';clear();}};
})();
"#;

pub(super) const CSS: &str = r#"
:root{--bg:#fbfaf7;--fg:#1d1d1f;--mut:#5c5c66;--line:#d9d6cf;--card:#fff;--acc:#2f5d8a;--accbg:#e8eff7;--warn:#8a4b00;--warnbg:#fff3df;--ok:#1f6b3a;--okbg:#e6f4ea;--ex:#f1efea;--code:#f1efea;--hl:#ffd54a}
@media (prefers-color-scheme:dark){:root:not([data-theme="light"]){--bg:#17181b;--fg:#ececef;--mut:#a3a3ad;--line:#34353b;--card:#1f2024;--acc:#8fb8e6;--accbg:#22303f;--warn:#f0b45a;--warnbg:#3a2a12;--ok:#8fd4a5;--okbg:#18301f;--ex:#25262a;--code:#25262a;--hl:#c99a10}}
:root[data-theme="dark"]{--bg:#17181b;--fg:#ececef;--mut:#a3a3ad;--line:#34353b;--card:#1f2024;--acc:#8fb8e6;--accbg:#22303f;--warn:#f0b45a;--warnbg:#3a2a12;--ok:#8fd4a5;--okbg:#18301f;--ex:#25262a;--code:#25262a;--hl:#c99a10}
*{box-sizing:border-box}html{scroll-padding-top:16px}body.has-player{scroll-padding-bottom:190px}body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.7 "Noto Sans JP","Hiragino Sans","Yu Gothic UI",sans-serif}
body.has-player{padding-bottom:180px}
.layout{display:flex;max-width:2200px;margin:0 auto}
.toc{position:sticky;top:0;align-self:flex-start;width:220px;max-height:100vh;overflow:auto;padding:24px 8px 24px 16px;font-size:13px}
.toc .tt{font-weight:700;color:var(--mut);margin-bottom:4px}.toc ol{margin:0;padding-left:18px}.toc a{color:var(--fg);text-decoration:none}.toc a:hover{text-decoration:underline}
main{flex:1;min-width:0;padding:24px 24px 48px}
@media (max-width:860px){.toc{display:none}}
h1{font-size:22px;margin:0 0 4px}h1 .sub{font-size:14px;font-weight:400;color:var(--mut);margin-left:10px}
h2{font-size:18px;margin:34px 0 8px;padding-bottom:4px;border-bottom:1px solid var(--line)}h3{font-size:15.5px;margin:20px 0 6px}
.idx td:nth-child(3),.idx th:nth-child(3){white-space:nowrap}.bmap{margin:8px 0 18px}.bmap svg{width:100%;max-width:1100px;height:auto;display:block}.bmap .bt{font-size:15px;font-weight:600;fill:var(--fg)}.bmap .bs{font-size:12px;fill:var(--mut)}.bmap figcaption{font-size:13.5px;margin-top:6px}.bmap figcaption p{margin:0 0 4px}.bmap figcaption ul{margin:0;padding-left:1.3em}
.files{font-size:13px;color:var(--mut);margin:0}.lead2{color:var(--mut);font-size:13.5px;margin:2px 0 8px}
.facts{font-size:13.5px;margin:2px 0 10px}.amount{font-size:13.5px;margin:2px 0 8px}p.nav{font-size:13.5px;margin:0 0 4px}ul.parts li{margin:3px 0}ul.examples{font-size:13.5px;margin:4px 0 8px;padding-left:1.4em}ol.howto{font-size:13.5px;margin:4px 0 8px;padding-left:1.4em}dfn.t{font-style:normal;border-bottom:1px dotted var(--mut);cursor:help}.dcols{display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:8px}.dcols ul{margin:2px 0;padding-left:1.3em;font-size:13.5px}ul.legend{font-size:13px;color:var(--mut);padding-left:1.3em;margin:10px 0}ul.legend li{margin:3px 0}
.exnote{background:var(--accbg);border-radius:6px;padding:6px 10px;font-size:13.5px}
[data-d=add]{background:#e6f4ea;box-shadow:inset 4px 0 0 #2e7d32}[data-d=chg]{background:#fff6dc;box-shadow:inset 4px 0 0 #e0a800}[data-d=old],[data-d=old] *{color:var(--mut);text-decoration:line-through}[data-d=old]{background:transparent}
.dbadge{display:inline-block;margin-left:8px;font-size:11.5px;font-weight:600;color:#8a6100;background:#fff6dc;border:1px solid #e0a800;border-radius:10px;padding:0 8px;vertical-align:middle}.dbadge.add{color:#1e5e22;background:#e6f4ea;border-color:#2e7d32}
.dsum{margin:4px 0 8px}.dgone{border:1px dashed #c0392b;border-radius:6px;padding:6px 10px;margin:8px 0}.dgl{font-size:12.5px;color:#c0392b;font-weight:600}.dgone [data-d=del],.dgone [data-d=del] *{text-decoration:line-through;color:var(--mut)}
.notice{background:var(--ex);border-radius:6px;padding:4px 10px;font-size:12px;color:var(--mut);margin-bottom:8px}.notice ul{margin:4px 0 0;padding-left:20px}main.solo{max-width:2200px;margin:0 auto;padding:24px 24px}
code{background:var(--code);padding:1px 4px;border-radius:3px;font-size:12.5px}code.wrap{word-break:break-all;white-space:pre-wrap}ul.later{margin:2px 0;padding-left:1.2em;font-size:12.5px}
.card{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:10px;margin:8px 0}
.scroll{overflow-x:auto}table{border-collapse:collapse;width:100%;font-size:13.5px;margin:6px 0}tbody td:first-child{min-width:8em}
th,td{border:1px solid var(--line);padding:5px 8px;text-align:left;vertical-align:top}th{background:var(--ex);font-weight:600}
table.kv{width:auto}table.kv th{white-space:nowrap}
.note{background:var(--accbg);border-left:3px solid var(--acc);padding:4px 10px;border-radius:4px;margin:4px 0;font-size:13.5px}
.inote{color:var(--mut);font-size:12.5px}.dim{color:var(--mut);font-size:12.5px}
.chg{background:var(--warnbg);color:var(--warn);border-radius:3px;padding:0 3px}
.cmn{display:inline-block;font-size:11.5px;color:var(--mut);border:1px solid var(--line);border-radius:8px;padding:0 6px;margin-right:4px}
.res{display:inline-block;font-size:12px;font-weight:600;border-radius:8px;padding:0 7px;white-space:nowrap}.res.ok{color:var(--ok);background:var(--okbg)}.res.ng{color:#c0392b;background:#fdecea}.res.na{color:var(--warn);background:var(--warnbg)}
.warnbox{background:var(--warnbg);color:var(--warn);border-radius:6px;padding:6px 10px}
details.reprint{border-top:2px dashed var(--line);margin:32px 0 0;padding-top:8px}details.reprint>summary{font-weight:700;font-size:15px}
details.terms{background:var(--card);border:1px solid var(--line);border-radius:8px;padding:4px 10px;margin:8px 0;font-size:13.5px}details.terms dl{display:grid;grid-template-columns:max-content 1fr;gap:2px 12px;margin:6px 0}details.terms dt{font-weight:600}details.terms dd{margin:0}
details.files{font-size:13px;color:var(--mut);margin:0}details.files ul{margin:2px 0;padding-left:1.4em}
.toc .nar{color:var(--acc);font-size:10px;margin-left:4px}a.idl{text-decoration:none}a.idl code{border-bottom:1px dotted var(--acc)}
ol.checks.nonum{list-style:none;padding-left:0}ol.checks .qn{color:var(--acc)}ol.checks .why{font-size:12.5px;color:var(--mut);margin:0 0 4px}details.items{margin:4px 0}details.items>summary{font-size:13px}ol.checks .imp{font-size:13.5px;color:var(--warn);margin:2px 0}

.go{font-size:12px;margin-left:4px}ol.checks{padding-left:22px}ol.checks li{margin:6px 0}ol.checks .adv{font-size:13px}ol.checks .tag{font-size:11.5px;color:var(--mut)}
details{margin:6px 0}summary{cursor:pointer;color:var(--acc)}pre{background:var(--code);padding:12px;border-radius:8px;overflow:auto;font-size:12.5px;line-height:1.5;white-space:pre-wrap;overflow-wrap:anywhere}
ul.items{list-style:none;margin:2px 0;padding-left:1em}ul.items li{margin:1px 0}.quote{border-left:3px solid var(--line);padding:2px 10px;margin:4px 0}
.tree{margin-left:14px;font-size:13px}.k{color:var(--acc)}.cm{color:var(--mut);font-style:italic}ol.tl{margin:0;padding-left:22px}
.fig{width:100%;height:auto;display:block;max-height:72vh}.fig text{fill:var(--fg);font-family:inherit}
.in{fill:var(--okbg);stroke:var(--ok);stroke-width:1.5}.ex{fill:var(--ex);stroke:var(--line)}.ctx{fill:var(--card);stroke:var(--acc);stroke-width:1.5}
.un{fill:var(--warnbg);stroke:var(--warn);stroke-dasharray:5 3}.lay{fill:var(--accbg)}.lay-no{fill:none;stroke:var(--line);stroke-dasharray:3 2}
.th{font-size:14px;font-weight:700}.tc{font-weight:600;text-anchor:middle}.tl{text-anchor:middle}.tm{font-size:12.5px}
.edge{stroke:var(--mut);stroke-width:1.4;stroke-dasharray:7 5;animation:edge-flow .9s linear infinite}
@keyframes edge-flow{to{stroke-dashoffset:-12}}@media (prefers-reduced-motion:reduce){.edge{animation:none}}.arh{fill:var(--mut)}.fig .el{font-size:11.5px;text-anchor:middle;fill:var(--mut);paint-order:stroke;stroke:var(--card);stroke-width:4px}.fig .tchg{text-anchor:middle;fill:var(--warn)}
.hl{outline:3px solid var(--hl);outline-offset:2px;background:color-mix(in srgb,var(--hl) 18%,transparent);transition:background .3s}
footer{margin-top:28px;font-size:12px;color:var(--mut)}
.pl{position:fixed;left:0;right:0;bottom:0;background:var(--card);border-top:1px solid var(--line);box-shadow:0 -4px 16px rgba(0,0,0,.08);padding:8px 16px;z-index:10}
.pl-row{max-width:2200px;margin:0 auto;display:flex;align-items:flex-end;gap:12px}.pl-side{display:flex;gap:8px;flex:0 0 auto;min-width:72px}
.pl-cast{width:72px;text-align:center;opacity:.35;transition:opacity .2s,transform .2s}.pl-cast.on{opacity:1;transform:translateY(-4px)}
.pl-cast img{width:72px;height:96px;object-fit:cover;object-position:top;display:block;margin:0 auto}
.pl-ini{display:flex;width:48px;height:48px;margin:0 auto;border-radius:50%;align-items:center;justify-content:center;color:#fff;font-weight:700;font-size:20px}
.pl-nm{font-size:11px;color:var(--mut);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.pl-vc{font-size:10px;color:var(--mut);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.c0 .pl-ini{background:#2e7d32}.c1 .pl-ini{background:#8e3b8e}.c2 .pl-ini{background:#1565c0}.c3 .pl-ini{background:#c2185b}
.pl-sub{flex:1;font-size:16px;min-height:2.2em;border-left:4px solid var(--line);padding:4px 10px;border-radius:4px}.pl-who{font-weight:700;margin-right:8px}
.pl-sub.c0{border-color:#2e7d32}.pl-sub.c0 .pl-who{color:#2e7d32}.pl-sub.c1{border-color:#8e3b8e}.pl-sub.c1 .pl-who{color:#8e3b8e}.pl-sub.c2{border-color:#1565c0}.pl-sub.c2 .pl-who{color:#1565c0}.pl-sub.c3{border-color:#c2185b}.pl-sub.c3 .pl-who{color:#c2185b}
.pl-ctl{max-width:2200px;margin:4px auto 0;display:flex;gap:8px;align-items:center;flex-wrap:wrap;font-size:13px}
.pl button{font:inherit;border:1px solid var(--line);background:var(--bg);color:var(--fg);border-radius:6px;padding:3px 10px;cursor:pointer}
.pl .pl-main{background:var(--acc);color:var(--bg);border-color:var(--acc);font-weight:600}.pl-pos{color:var(--mut)}
.pl-speed select{font:inherit;background:var(--bg);color:var(--fg);border:1px solid var(--line);border-radius:4px}.pl-credit{margin-left:auto;color:var(--mut);font-size:12px}

.bluf{border-left:6px solid var(--acc);background:var(--accbg);padding:12px 16px;border-radius:8px;margin:8px 0 12px}
.bluf-main{font-size:20px;margin:0 0 6px}.bluf-cats{margin:0 0 4px;line-height:2}.bluf-sub,.bluf-block{margin:4px 0 0;color:var(--mut);font-size:14px}.bluf-block{color:var(--warn)}
.cat{display:inline-block;font-size:12.5px;font-weight:700;padding:1px 8px;border-radius:999px;border:1.5px solid currentColor;white-space:nowrap;text-decoration:none}
.cat.watch{color:#B34700;background:#fff1e6}.cat.bulk{color:#005a8f;background:#e7f2fa}.cat.check{color:#4a5568;background:#eef0f3}
@media (prefers-color-scheme:dark){:root:not([data-theme="light"]) .cat.watch{color:#ffb27a;background:#3a2414}:root:not([data-theme="light"]) .cat.bulk{color:#8cc8f0;background:#13293a}:root:not([data-theme="light"]) .cat.check{color:#c3cad6;background:#262a31}}
:root[data-theme="dark"] .cat.watch{color:#ffb27a;background:#3a2414}:root[data-theme="dark"] .cat.bulk{color:#8cc8f0;background:#13293a}:root[data-theme="dark"] .cat.check{color:#c3cad6;background:#262a31}
.stages{display:flex;flex-wrap:wrap;align-items:center;gap:6px;margin:10px 0 14px}
.st{display:inline-flex;align-items:center;gap:6px;padding:6px 10px;border:1.5px solid var(--line);border-radius:8px;color:var(--fg);text-decoration:none;background:var(--card);font-size:14px}
.st-m{font-weight:700;width:1.2em;text-align:center}.st.ok .st-m{color:var(--ok)}.st.stale .st-m{color:var(--warn)}.st.none .st-m{color:var(--mut)}
.st-w{font-size:12px;color:var(--mut)}.st.cur{border:2.5px solid var(--acc);box-shadow:0 0 0 3px var(--accbg)}.st-here{font-size:11.5px;font-weight:700;color:var(--acc);margin-left:2px}.st-ar{color:var(--mut)}
.pfig{margin:8px 0 16px;background:var(--card);border:1px solid var(--line);border-radius:10px;padding:12px}.pfig figcaption{font-size:13.5px;color:var(--mut);margin-top:8px;line-height:1.7}
.pmap{max-width:960px;margin:0 auto}.pnode{fill:var(--card);stroke-width:2}.pnt{font-weight:700;text-anchor:middle}.pnn{font-size:11.5px;text-anchor:middle;fill:var(--mut)!important}
.pe{stroke:var(--mut);stroke-width:1.8}.pe.warn{stroke:#D55E00;stroke-width:2.4;stroke-dasharray:6 4}.pah{fill:var(--mut)}.pwh{fill:#D55E00}
.pel{font-size:12px;text-anchor:middle;fill:var(--mut)!important;paint-order:stroke;stroke:var(--card);stroke-width:5px}
.lg{font-weight:700}.lg.warn{color:#D55E00}
.wflow .wfnow{margin:0 0 10px;padding:10px 14px;border-left:5px solid #D55E00;background:var(--warnbg);border-radius:6px}.wfnow b{color:#fff;background:#D55E00;border-radius:999px;padding:1px 11px}.wfpl{font-weight:700;font-size:16px}.wfnx{font-size:14px}
.wfl{width:100%;min-width:980px;max-width:1300px;display:block}.wfe{fill:none;stroke:var(--mut);stroke-width:1.5}.wfah{fill:var(--mut)}.wfl-l{font-size:12px;fill:var(--mut);text-anchor:middle;paint-order:stroke;stroke:var(--card);stroke-width:5px}
.wfn{fill:var(--card);stroke:var(--mut);stroke-width:1.3}.wfn.q{fill:var(--ex)}.wfn.end{fill:var(--accbg);stroke:var(--acc)}.wfn.st{stroke:var(--acc);stroke-width:1.8}.wfn.valid{fill:var(--okbg);stroke:var(--ok)}.wfn.sig.stale{fill:var(--warnbg);stroke:var(--warn)}.wfn.sig.none{fill:var(--ex)}.wfn.wfn.wfn.now{stroke:#D55E00;stroke-width:4.5}
.wft,.wfs,.wfd,.wfk{text-anchor:middle;fill:var(--fg)}.wft{font-size:13.5px}.wfs{font-size:16px;font-weight:700}.wfd{font-size:12.5px}.wfk{font-size:13.5px;font-weight:700}.wfk.valid{fill:var(--ok)}.wfk.stale{fill:var(--warn)}.wfk.none{fill:var(--mut)}.wfp rect{fill:#D55E00}.wfp text{fill:#fff;font-size:13px;font-weight:700;text-anchor:middle}
table:has(.vact){table-layout:fixed;min-width:900px}table:has(.vact) th:nth-child(1){width:12%}table:has(.vact) th:nth-child(2),table:has(.vact) th:nth-child(3){width:20%}table:has(.vact) th:nth-child(4){width:26%}table:has(.vact) td{overflow-wrap:anywhere}pre.verb.vact{margin:0 0 6px;white-space:pre-wrap;overflow-wrap:anywhere}
.secchain{border:1px solid var(--line);border-radius:8px;padding:8px 10px;margin:8px 0;background:var(--bg)}.sch{font-weight:700;font-size:14px;margin-bottom:6px}.scr{display:flex;flex-wrap:wrap;align-items:stretch;gap:6px}.sc{flex:1 1 150px;border:2px solid #D55E00;border-radius:8px;padding:6px 8px;font-size:13.5px;background:var(--card)}.sc b{display:inline-flex;width:20px;height:20px;border-radius:50%;background:#D55E00;color:#fff;align-items:center;justify-content:center;margin-right:6px;font-size:12px}.sc.off{border-style:dashed;border-color:var(--line);color:var(--mut)}.sc.off b{background:var(--mut)}.sc.res{border-color:#B34700;background:#fff1e6;color:#7a2e00}.sci{font-size:12px;color:var(--mut);margin:4px 0 0;padding-left:1.1em}.scar{align-self:center;color:#D55E00;font-weight:700}.scn{font-size:12.5px;color:var(--mut);margin-top:6px}.fgrps{display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:10px;margin:8px 0}.fgrp{border:1px solid var(--line);border-top:6px solid var(--c);border-radius:8px;padding:8px 10px;background:var(--card)}.fgh{font-weight:700}.fgrp ul{margin:6px 0 0;padding-left:1.2em;font-size:14px}.iflow{display:flex;flex-wrap:wrap;align-items:stretch;gap:6px}.ifs{flex:1 1 140px;border:1.5px solid var(--acc);border-radius:8px;padding:8px;background:var(--card);display:flex;flex-direction:column;gap:2px;font-size:13.5px}.ifs em{font-style:normal;color:var(--mut);font-size:12.5px}.ifa{align-self:center;color:var(--mut);font-weight:700}.ifnote{margin-top:8px;font-size:13.5px}.bluf-rec{margin:6px 0 0;font-size:14px}.pnum{fill:var(--card);stroke:var(--mut);stroke-width:1.5}.pnum.warn{stroke:#D55E00;stroke-width:2}.pnt2{font-size:12px;font-weight:700;text-anchor:middle}.plbl{font-size:12.5px;font-weight:700;text-anchor:middle;fill:var(--fg);paint-order:stroke;stroke:var(--card);stroke-width:4px;stroke-linejoin:round}.plbl.warn{fill:#B34700}.rlegend{list-style:none;padding:0;margin:8px auto 0;max-width:1400px;display:grid;gap:4px;font-size:13.5px}.rlegend li{display:flex;align-items:center;gap:6px;flex-wrap:wrap}.rlegend .ln{display:inline-flex;width:20px;height:20px;border-radius:50%;border:1.5px solid var(--mut);align-items:center;justify-content:center;font-size:12px}.rlegend li.warn .ln{border-color:#D55E00;color:#B34700}pre.verb{background:var(--code);border-radius:6px;padding:8px 10px;margin:6px 0;font-size:12.5px;line-height:1.55;white-space:pre;overflow-x:auto;word-break:normal;overflow-wrap:normal;max-width:100%}.dnav{display:flex;flex-wrap:wrap;gap:10px;align-items:baseline;font-size:13.5px}.dnav .pn a{text-decoration:none}.allparts summary{cursor:pointer;color:var(--acc)}.allparts ul{margin:4px 0;padding-left:1.2em}.evid{list-style:none;padding:0;margin:4px 0 0;font-size:12px;min-width:17em}.evid li{margin:2px 0;white-space:nowrap}.evid code{white-space:nowrap;overflow-wrap:normal;word-break:normal}.mk{font-weight:700;margin-right:4px}.mk.ok{color:var(--ok)}.mk.ng{color:#B34700}.mk.na{color:var(--mut)}.flows{margin:0 0 16px}table:has(.vtest) td:last-child,table:has(.vtest) th:last-child{min-width:18em}table:has(.vtest) td:nth-child(4),table:has(.vtest) th:nth-child(4){min-width:14em}.qgrid{display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:10px}.qcard{border:1px solid var(--line);border-radius:10px;padding:8px 12px;background:var(--card)}.qcard p{margin:4px 0;font-size:13.5px}.qh{font-weight:700}.qrow{display:grid;grid-template-columns:8em 1fr 4em;gap:6px;align-items:center;font-size:12.5px;margin:3px 0}.qbar{height:10px;background:var(--ex);border-radius:3px;overflow:hidden}.qbar span{display:block;height:100%}.qv{text-align:right}.vreq{font-size:14px;margin:2px 0 6px}.vwhen{margin-top:4px}.vact{white-space:pre-wrap;max-height:16em;overflow:auto}.vtest{margin:4px 0 0;font-size:12.5px}.vcode summary{cursor:pointer;color:var(--acc);font-size:12.5px}.vcode pre{max-height:22em;overflow:auto}.fsteps{margin:6px 0 12px;padding-left:1.6em;font-size:14px}.fsteps li{margin:4px 0}.fsteps li div{color:var(--fg)}.exl li code{font-size:13px}.oof{margin:6px 0;padding-left:1.6em}.oof li{padding:3px 0;font-size:14px}.flows ul{list-style:none;padding:0;margin:6px 0}.flows li{display:flex;flex-wrap:wrap;align-items:center;gap:6px;padding:5px 0;border-bottom:1px dashed var(--line);font-size:14px}.flows li:has(.fch){display:grid;grid-template-columns:7em 1fr auto;column-gap:8px;row-gap:3px}.flows li:has(.fch) .fch{grid-column:2/4;grid-row:2}.flows li:has(.fch) .fid{min-width:0}.flows li:has(.fch) .fti{min-width:0}.flows li:has(.fch) .cat{grid-column:2/4}
.fid{font-family:ui-monospace,monospace;font-size:12.5px;color:var(--mut);min-width:7em}.fti{min-width:16em;flex:1}.fch{display:flex;flex-wrap:wrap;align-items:center;gap:4px}.fa{color:var(--mut)}.fn{font-size:12px;color:var(--mut)}
.chip{display:inline-block;padding:1px 8px;border-radius:6px;font-size:12.5px;border-left:5px solid var(--c);background:color-mix(in srgb,var(--c) 12%,var(--card))}
.glance{margin:4px 0 16px}.glance-h{font-weight:700;font-size:14px;margin:6px 0}.glance-l{list-style:none;padding:0;margin:0;display:grid;gap:6px}
.glance-l a{display:flex;gap:8px;align-items:center;padding:8px 10px;border:1px solid var(--line);border-radius:8px;background:var(--card);color:var(--fg);text-decoration:none}.glance-l a:hover{border-color:var(--acc)}
.glance-l .qn{display:inline-flex;width:26px;height:26px;border-radius:50%;background:var(--acc);color:#fff;align-items:center;justify-content:center;flex:0 0 auto}
.glance-l .qt{flex:1}
.ans{margin:4px 0 16px;border:1px solid var(--line);border-radius:10px;background:var(--card);padding:8px 12px}.ans summary{font-weight:700;cursor:pointer}
.an-g{display:grid;grid-template-columns:repeat(auto-fit,minmax(230px,1fr));gap:10px;margin-top:8px}
.an{border-top:4px solid var(--acc);background:var(--bg);border-radius:6px;padding:8px 10px;font-size:14px;line-height:1.7}.an-t{font-weight:700;font-size:15.5px}.an-a{margin:2px 0 4px}.an-l{color:var(--ok)}.an-u{color:var(--warn)}
.mcards{display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:10px}.mcard{border:1px solid var(--line);border-top:6px solid var(--c);border-radius:8px;padding:8px 10px;background:var(--card)}
.mh{font-weight:700;display:flex;flex-wrap:wrap;gap:6px;align-items:center}.aggs{margin:6px 0;display:flex;flex-wrap:wrap;gap:4px}.agg{font-size:12.5px;padding:1px 6px;border-radius:5px;background:color-mix(in srgb,var(--c) 14%,var(--card))}
.mrow{display:grid;grid-template-columns:4.5em 1fr 2.5em;align-items:center;gap:6px;font-size:13px}.mrow b{text-align:right}.bar{height:8px;background:var(--ex);border-radius:4px;overflow:hidden}.bar span{display:block;height:100%;background:var(--c)}
.heat{border-collapse:separate;border-spacing:3px;font-size:13px}.heat th,.heat td{border:none;padding:4px 6px}.heat .hc{border-bottom:4px solid var(--c);font-size:12.5px;white-space:nowrap}
.heat .hf{text-align:left;font-weight:600;white-space:nowrap;background:none}.heat .hm{text-align:center;font-weight:700;min-width:44px;background:color-mix(in srgb,var(--c) var(--p),var(--card));border-radius:4px}.heat .hm0{background:var(--ex);border-radius:4px;min-width:44px}
.hq{white-space:nowrap}.qb{display:inline-block;margin:0 2px;padding:0 6px;border-radius:999px;font-size:12px;font-weight:700;text-decoration:none;border:1.5px solid currentColor}.qb.watch{color:#B34700}.qb.check{color:var(--acc)}
.meter{padding:4px 2px}.mbig{font-size:16px}.mbig b{font-size:34px}.mbar{display:flex;height:18px;border-radius:9px;overflow:hidden;background:var(--ex);margin:6px 0}
.mbar .p{background:#009E73}.mbar .f{background:#D55E00}.mbar .n{background:#E69F00}.mbar .z{background:#999}
.mleg{display:flex;flex-wrap:wrap;gap:14px;font-size:13.5px}.mleg .p{color:var(--ok)}.mleg .f{color:#B34700}.mcaut{margin:8px 0 0;color:var(--warn);font-weight:700}
.qcard{border:1px solid var(--line);border-left:6px solid var(--acc);border-radius:8px;padding:10px 14px;margin:0 0 14px;background:var(--card)}.qcard.watch{border-left-color:#D55E00}.qcard.bulk{border-left-color:#0072B2}.qcard.check{border-left-color:#8a94a6}
.qhead{display:flex;gap:10px;align-items:center;margin-bottom:4px}.qq{font-size:16.5px;font-weight:700;line-height:1.6;margin-bottom:4px}
.howbox{margin:6px 0 10px;border:1px solid var(--line);border-radius:8px;padding:6px 12px;background:var(--card)}.howbox summary{cursor:pointer;font-weight:600}
.pl{padding:4px 12px}.pl-cast,.pl-cast img{width:44px}.pl-cast img{height:52px}.pl-side{min-width:44px}.pl-vc{display:none}.pl-sub{font-size:15px;min-height:1.8em}
body.has-player{padding-bottom:120px}

body{word-break:auto-phrase;line-break:strict;overflow-wrap:break-word}h1,h2,h3,.qq,.bluf-main{text-wrap:balance}p,li,.lead2{text-wrap:pretty}code,.fid,.sci{word-break:normal;overflow-wrap:anywhere}
.design-go a{display:inline-block;font-weight:700;padding:8px 14px;border:2px solid var(--acc);border-radius:8px;text-decoration:none}

.uml{max-width:1000px;margin:0 auto}.uact circle,.uact line{fill:none;stroke:var(--fg);stroke-width:1.8}.ulbl{text-anchor:middle;font-size:13px;font-weight:700}
.uline{stroke:var(--mut);stroke-width:1.5}.uline.dash{stroke-dasharray:5 4}.uline.thin{stroke-width:1}.uel{font-size:12px;text-anchor:middle;fill:var(--mut)!important}
.usys{fill:var(--accbg);stroke:var(--acc);stroke-width:2}.usyst{font-weight:700;font-size:16px;text-anchor:middle}.usyss{font-size:11.5px;text-anchor:middle;fill:var(--mut)!important}.uchip{font-size:13.5px;text-anchor:middle;font-weight:600}
.uext{fill:var(--ex);stroke:var(--mut);stroke-dasharray:5 4}.uextt{text-anchor:middle;font-weight:600}.uextd{text-anchor:middle;fill:var(--mut)}.ubound{fill:none;stroke:var(--fg);stroke-width:1.5}.ucase{stroke-width:1.5}.ucaset{text-anchor:middle}
.upks{display:grid;grid-template-columns:repeat(auto-fit,minmax(340px,1fr));gap:12px}.upk{border:2px solid var(--c);border-radius:4px;background:color-mix(in srgb,var(--c) 5%,var(--card))}
.upk-t{display:inline-block;background:var(--c);color:#fff;font-weight:700;padding:2px 10px;border-radius:0 0 6px 0;font-size:14px}.upk-t .dim{color:#fff;opacity:.85}.upk-b{padding:8px 10px}
.ucls-g{display:flex;flex-wrap:wrap;gap:8px}.ucls{border:1.5px solid var(--fg);background:var(--card);min-width:150px;flex:1 1 150px;font-size:13px}.ucls-h{border-bottom:1.5px solid var(--fg);padding:4px 6px;text-align:center}.ucls-h b{display:block}.ucls-r{padding:2px 6px;color:var(--mut);font-size:12.5px}
.st2{font-size:11px;color:var(--mut)}.uvos{margin-top:8px;display:flex;flex-wrap:wrap;gap:4px;align-items:center}.uvo{font-size:12px;border:1px solid var(--line);border-radius:4px;padding:0 6px;background:var(--card)}.upk-p,.upk-r{font-size:12.5px;color:var(--mut);margin-top:6px}
.uobjs{display:flex;flex-wrap:wrap;align-items:center;gap:8px}.uobj-w{display:flex;flex-direction:column;align-items:center}.uobj-via{font-size:11.5px;color:var(--mut);margin-bottom:2px}.uobj{border:1.5px solid var(--fg);background:var(--card);min-width:200px;font-size:13px;border-top:5px solid var(--c)}.uobj-h{padding:4px 8px;border-bottom:1px solid var(--fg);text-align:center;font-weight:600}.uobj-a{padding:4px 8px;font-family:ui-monospace,monospace;font-size:12px}.uobj-ar{font-weight:700;color:var(--mut);display:flex;flex-direction:column;align-items:center;line-height:1.1}.uobj-ar small{font-weight:400;font-size:11px}.uobj{min-width:150px}.uvosd{margin-top:8px;font-size:13px}.uvosd summary{cursor:pointer;color:var(--acc)}
"#;

// ---------------------------------------------------------------- sdh explain のサーバーが使うページ

/// 最初のページ（仕様の全体像）の表の 1 行。
#[derive(Debug, Clone, Default)]
pub struct IndexRow {
    pub bundle: String,
    /// 確かめ方（審査・承認）と、その状態（signoff の VALID・STALE など）
    pub how: String,
    pub status: String,
    /// 解説の台本の状態（「あり」「古い」「なし」など）
    pub script: String,
    /// 台本に問題があるか
    pub script_bad: bool,
    /// 要チェック項目の数（その工程成果物の種類の規則がまだ無いときは None）
    pub checks: Option<usize>,
    /// 失効しているとき、前回の審査・承認の記録から変わった要素の数
    pub changed: usize,
    /// 解説を聞き終えるまでのおよその時間（秒。台本が無ければ None）
    pub seconds: Option<f64>,
    /// 要判断事項と要約のページの字数
    pub chars: Option<usize>,
    /// 畳みを全部開いたときの字数
    pub chars_all: Option<usize>,
    /// 次にすること
    pub next: String,
}

/// 最初のページの、どの仕様のいつの姿かの情報。
#[derive(Debug, Clone, Default)]
pub struct IndexInfo {
    /// 案件の名前
    pub project: String,
    /// 作った日時
    pub at: String,
    /// 今のコミット（短い ID）と枝
    pub commit: String,
    pub branch: String,
    /// 仕様にコミットしていない変更があるか
    pub dirty: bool,
    /// 今のコミットのテストの受領証があるか（作業の流れの図の、いまの位置に使う）
    pub tested: bool,
    /// このシステムの姿（コンテキストの名前と、機能仕様の題名）。仕様のどこにも製品の説明が無くても、何をするものかが分かるように
    pub contexts: Vec<String>,
    pub features: Vec<(String, String)>,
    /// このシステムの目的（context-map.yaml の purpose）
    pub purpose: String,
    /// 目的と背景の囲み（HTML）
    pub why: String,
    /// コンテキストと関係の図と、コンテキストの色で分けた機能の一覧（HTML）
    pub overview: String,
}

/// 審査・承認の状態の札。色と記号と言葉で、済んだか・し直しが要るか・まだかが、ひと目で分かるようにする。
/// how は「審査」か「承認」、status は signoff の状態。
pub fn signoff_tag(how: &str, status: &str) -> String {
    let (cls, word, tip) = match status {
        crate::signoff::VALID => ("valid", format!("✓ {how}済み"), "記録した後に、内容は変わっていません（有効）"),
        crate::signoff::STALE => ("stale", format!("！ 再{how}が必要"), "記録した後に内容が変わったか、前の工程の確認が済んでいません（失効）"),
        _ => ("none", format!("○ 未{how}"), "まだ記録がありません"),
    };
    format!("<span class=\"sg {cls}\" title=\"{tip}\">{word}</span>")
}

/// 確かめ方と状態の言葉の説明（一覧の下に出す）。
const INDEX_LEGEND: &str = "<ul class=\"legend\">\
<li><b>審査</b>：書いた人も含めて人が確認し、次の工程へ進めてよいと記録すること（検査範囲・戦略設計）。<b>承認</b>：原則として書いた人以外が確認して記録すること（戦術設計から後）。</li>\
<li><span class=\"sg valid\">✓ 審査済み</span> <span class=\"sg valid\">✓ 承認済み</span>：記録した後に、内容が変わっていない（有効）。<br><span class=\"sg stale\">！ 再審査が必要</span> <span class=\"sg stale\">！ 再承認が必要</span>：記録した後に内容が変わったか、前の工程の確認が済んでいない（失効）。要判断事項の一覧の「前回から変わったもの」を確認して、記録し直す。<br><span class=\"sg none\">○ 未審査</span> <span class=\"sg none\">○ 未承認</span>：まだ記録が無い。</li>\
<li>下の表の上の行から順に進めます（前の工程が、後の工程の前提になるため）。工程成果物の名前を押すと、決まっている内容（概要）が開きます。「人が決めること」の件数を押すと、その工程の要判断事項が開きます。字数は、その要判断事項を読む量です。</li>\
</ul>";

/// 時間の書き方（分）。
fn minutes_text(sec: f64) -> String {
    let m = (sec / 60.0).round().max(1.0);
    format!("約 {m} 分")
}

/// 最初のページ（仕様の全体像）。どの仕様のいつの姿か、重なりの図と、工程成果物ごとの行（全体解説と要チェック項目を、別のリンクで出す）。
/// まだ 1 件も無い種類（機能仕様など）も行を出し、図と表が食い違わないようにする。
pub fn index_page(rows: &[IndexRow], info: &IndexInfo) -> String {
    let mut facts = vec![];
    if !info.project.is_empty() {
        facts.push(format!("案件 <b>{}</b>", esc(&info.project)));
    }
    if !info.commit.is_empty() {
        let br = if info.branch.is_empty() { String::new() } else { format!("（{}）", esc(&info.branch)) };
        facts.push(format!("コミット {}{br}{}", code(&info.commit), if info.dirty { "<span class=\"res na\">仕様にコミットしていない変更あり</span>" } else { "" }));
    }
    if !info.at.is_empty() {
        facts.push(format!("作成 {}", esc(&info.at)));
    }
    let total: f64 = rows.iter().filter_map(|r| r.seconds).sum();
    if total > 0.0 {
        facts.push(format!("解説の合計 {}", minutes_text(total)));
    }
    let facts = if facts.is_empty() { String::new() } else { format!("<p class=\"facts\">{}</p>", facts.join("　")) };
    let mut sys = String::new();
    if !info.features.is_empty() || !info.contexts.is_empty() || !info.purpose.is_empty() {
        sys.push_str("<h2 id=\"system\">このシステムでできること</h2>");
        sys.push_str(&info.why);
        if !info.contexts.is_empty() {
            sys.push_str(&format!("<p>業務を {} つに区切って作っています：{}。</p>", info.contexts.len(), esc(&info.contexts.join("・"))));
        }
        if !info.overview.is_empty() {
            sys.push_str(&info.overview);

        } else if !info.features.is_empty() {
            let li: String = info.features.iter().map(|(id, t)| format!("<li>{}（{}）</li>", esc(t), esc(id))).collect();
            let note = "";
            sys.push_str(&format!("<p>機能は {} 件です（機能仕様の題名）。{note}</p><ul class=\"cols\">{li}</ul>", info.features.len()));
        }
        sys.push_str("<h2 id=\"how\">作業の流れと、いまの位置</h2>");
    }
    let flow = super::workflow::figure(rows, info.tested);
    let mut body = format!(
        "{}<h1>仕様の全体像</h1>{facts}{sys}<p class=\"lead2\">仕様は、いくつかの部分に分けて、部分ごとに人が内容を確認して記録します（審査・承認。下の説明を参照）。この部分を「工程成果物」と呼びます。</p>{flow}\
{INDEX_LEGEND}<p class=\"lead2\">資料は 2 つに分かれています。<b>要判断事項の一覧</b>は、審査・承認で人が決めることだけを、全工程で 1 つにまとめた資料です（<a href=\"/j/\">要判断事項の一覧を開く</a>）。<b>設計資料</b>（概要・全文・原文）は、工程ごとに、決まっていることを書いた資料です。どの資料で何が見られるかは、<a href=\"/m/\">資料の案内</a>にまとめています。</p>\
<div class=\"scroll\"><table class=\"idx\"><thead><tr><th>工程成果物</th><th>内容</th><th>審査・承認</th><th>次にすること</th><th>人が決めること</th></tr></thead><tbody>",
        gnav("", Here::Index)
    );
    for r in rows {
        let cls = if r.script_bad { " class=\"bad\"" } else { "" };
        let change = r.bundle.starts_with("change:");
        // 決め終えた工程・規則の無い工程は、件数を出さない
        let label = match r.checks {
            Some(0) => "決めることはありません".to_string(),
            Some(n) => format!("決めること {n} 件"),
            None if r.status == crate::signoff::VALID => "決め終えた記録を見る".to_string(),
            None => "内容を見る".to_string(),
        };
        // 台本は、使えるときは時間だけを出し、無い・古い・問題があるときだけ状態を出す
        let mut size = vec![];
        if let Some(c) = r.chars {
            match r.chars_all {
                Some(a) if a > c => size.push(format!("読む量 {} 字（折りたたみも開くと {} 字）", fmt_n(c), fmt_n(a))),
                _ => size.push(format!("読む量 {} 字", fmt_n(c))),
            }
        }
        if r.script == "あり" {
            if let Some(x) = r.seconds {
                size.push(format!("解説 {}", minutes_text(x)));
            }
        } else {
            size.push(format!("音声の解説：{}", esc(&r.script)));
        }
        let size = if size.is_empty() { String::new() } else { format!("<div class=\"dim\">{}</div>", size.join("・")) };
        let changed = if r.changed > 0 { format!("<div class=\"dim\">前回から変わった要素 {} 件</div>", r.changed) } else { String::new() };
        // 工程成果物の名前から、決まっている内容（概要）へ。変更要求は、変更の解説へ
        let name = format!("<a href=\"/{}/{}\">{}</a>", if change { "b" } else { "s" }, pct(&r.bundle), esc(&bundle_name(&r.bundle)));
        body.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}{changed}</td><td>{}</td><td{cls}><a href=\"/b/{}\">{label}</a>{size}</td></tr>",
            name,
            esc(purpose(&r.bundle)),
            signoff_tag(&r.how, &r.status),
            esc(&r.next),
            pct(&r.bundle),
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
pub fn checks_page(s: &Spec, v: &View) -> String {
    // 済んだ工程の項目は、要判断事項の一覧に無いので、工程の見出しへ移る
    let settled = crate::signoff::evaluate(s, &v.bundle, crate::cli::VERSION).status == crate::signoff::VALID;
    let _blocks = BlocksGuard::set(&v.files);
    let name = bundle_name(&v.bundle);
    let mut body = format!(
        "{}<h1>{}<span class=\"sub\">要チェック項目（{}のときに人が決めること）</span></h1><p class=\"lead2\">sdh コマンドの規則が見つけたものです。「本文で見る」を押すと、全体解説の本文の該当する場所へ移ります。</p>",
        gnav(&v.bundle, Here::Checks),
        esc(&name),
        signoff_word(&v.bundle)
    );
    if v.no_rules {
        body.push_str(&format!("<p>{}の要チェック項目を見つける規則は、まだありません。</p>", esc(&name)));
    } else if v.questions.is_empty() {
        body.push_str("<p>要チェック項目はありません。</p>");
    } else {
        body.push_str("<ol class=\"checks\">");
        for (i, q) in v.questions.iter().enumerate() {
            let at = if settled { String::new() } else { format!("#q-{}", i + 1) };
            body.push_str(&format!("<li>{} <a class=\"go\" href=\"/b/{}{at}\">要判断事項の一覧で見る</a>{}</li>", marked_txt(&q.title), pct(&v.bundle), question_body(q, signoff_word(&v.bundle), true)));
        }
        body.push_str("</ol>");
    }
    solo_page(&format!("{}要チェック項目", with_no(&name)), &body)
}

/// ページの種類（全部のページの上の案内で、今いる場所を示すため）。
#[derive(Clone, Copy)]
pub(super) enum Here<'a> {
    Index,
    Map,
    Sheet,
    Design,
    Detail(&'a str),
    Raw,
    Checks,
    Other(&'a str),
}

const STAGES: [(&str, &str); 5] = [("field", "検査範囲"), ("strategy", "戦略設計"), ("model", "戦術設計"), ("feature", "機能仕様"), ("verify", "実装と検証")];

/// 全部のページの上に置く案内。1 行目は今いる場所（パンくず）、2 行目は工程の切り替えと、同じ工程の資料の種類の切り替え。
/// どこに行けば何が見られるかは「資料の案内」（/m/）にまとめる。
pub(super) fn gnav(bundle: &str, here: Here) -> String {
    let stage = if bundle.is_empty() { "" } else { kind_of(bundle) };
    let change = bundle.starts_with("change:");
    let kind_label = match here {
        Here::Index => "",
        Here::Map => "資料の案内",
        Here::Sheet => if change { "変更の解説" } else { "要判断事項の一覧" },
        Here::Design => "概要（決まっていること）",
        Here::Detail(_) => "全文",
        Here::Raw => "原文",
        Here::Checks => "要チェック項目",
        Here::Other(l) => l,
    };
    let mut crumb = String::from("<a href=\"/\">仕様の全体像</a>");
    if matches!(here, Here::Sheet) && !change {
        crumb.push_str(" › <b>要判断事項の一覧</b>");
    } else if !bundle.is_empty() {
        crumb.push_str(&format!(" › <b>{}</b>", esc(&bundle_name(bundle))));
    }
    if !kind_label.is_empty() && !(matches!(here, Here::Sheet) && !change) {
        crumb.push_str(&format!(" › {}", esc(kind_label)));
    }
    if let Here::Detail(l) = here {
        crumb.push_str(&format!(" › {}", esc(l)));
    }
    // 工程の切り替え：今と同じ種類の資料へ（要判断事項の一覧なら要判断事項の一覧へ、ほかは概要へ）
    let to = |b: &str| match here {
        Here::Sheet | Here::Checks => format!("/b/{b}"),
        Here::Raw => format!("/r/{b}"),
        _ => format!("/s/{b}"),
    };
    let stages: String = STAGES
        .iter()
        .map(|(b, l)| if *b == stage && !change { format!("<a class=\"gst on\" href=\"{}\" aria-current=\"page\">{l}</a>", to(b)) } else { format!("<a class=\"gst\" href=\"{}\">{l}</a>", to(b)) })
        .collect::<Vec<_>>()
        .join("<span class=\"gar\">→</span>");
    let mut kinds = String::new();
    if !bundle.is_empty() {
        let b = pct(bundle);
        // 要判断事項の一覧は設計資料とは別の資料なので、ここ（設計資料の種類の切り替え）には並べない
        let mut ks: Vec<(String, &str, &str, bool)> = vec![];
        if change {
            ks.push((format!("/b/{b}"), "変更の解説", "変える内容と決めること", matches!(here, Here::Sheet | Here::Checks)));
        } else {
            ks.push((format!("/s/{b}"), "概要", "決まっていること・図", matches!(here, Here::Design)));
            ks.push((format!("/d/{b}/"), "全文", "細部まで全部", matches!(here, Here::Detail(_))));
        }
        ks.push((format!("/r/{b}"), "原文", "YAML のまま", matches!(here, Here::Raw)));
        kinds = ks.iter().map(|(h, l, d, on)| format!("<a class=\"gk{}\" href=\"{h}\"{}><b>{l}</b><span>{d}</span></a>", if *on { " on" } else { "" }, if *on { " aria-current=\"page\"" } else { "" })).collect();
        kinds = format!("<div class=\"gkinds\" aria-label=\"この工程の資料\">{kinds}</div>");
    }
    format!(
        "<nav class=\"gnav\" aria-label=\"資料の中の位置\"><div class=\"gtop\"><span class=\"gcrumb\">{crumb}</span><span class=\"gdocs\">{}<a class=\"gdoc{}\" href=\"{}\">要判断事項の一覧</a><a class=\"gmap{}\" href=\"/m/\">資料の案内</a></span></div><div class=\"gstages\" aria-label=\"工程\">{stages}</div>{kinds}</nav>",
        super::search::search_box(),
        if matches!(here, Here::Sheet) && !change { " on" } else { "" },
        if bundle.is_empty() || change { "/j/".to_string() } else { format!("/b/{}", pct(bundle)) },
        if matches!(here, Here::Map) { " on" } else { "" }
    )
}

/// 資料の案内。どの資料で何が分かるか（種類ごと）、工程ごとの行き先、やりたいことからの行き先を 1 枚にまとめる。
pub fn render_map(s: &Spec) -> String {
    let bundles = crate::signoff::all_bundles(s);
    let mut body = gnav("", Here::Map);
    body.push_str("<h1>資料の案内<span class=\"sub\">どこに行けば、何が見られるか</span></h1>");
    // 1. 資料の種類と、読む順
    body.push_str("<h2 id=\"map-kinds\">資料の種類と、読む順</h2><p class=\"lead2\">設計資料は、左から順に、広い所から細かい所へ進みます。審査・承認で決めることは、別の資料の要判断事項の一覧にまとめています。</p>");
    body.push_str("<div class=\"mkinds\">");
    let kinds = [
        ("仕様の全体像", "最初のページ", "このシステムの目的と背景、全体の図（システム関連図・ユースケース図）、工程の一覧と、それぞれの審査・承認の状態。", "/"),
        ("概要", "工程ごと・内容を知りたいとき", "その工程で<b>決まっていること</b>。動く図（マウスを載せると説明が出る）と要約。決めることは書きません。", ""),
        ("全文", "細部を確認するとき", "要求・不変条件・関係などを 1 件ずつ、全部。概要の「全文」から開きます。", ""),
        ("原文", "書かれたとおりに見たいとき", "仕様の YAML のファイルそのもの。", ""),
    ];
    for (i, (name, when, what, href)) in kinds.iter().enumerate() {
        let link = if href.is_empty() { String::new() } else { format!("<a href=\"{href}\">開く</a>") };
        body.push_str(&format!("<div class=\"mkind\"><div class=\"mkn\"><b>{}</b> {name}</div><div class=\"mkw\">{when}</div><p>{what}</p>{link}</div>", i + 1));
        if i + 1 < kinds.len() {
            body.push_str("<span class=\"mkar\" aria-hidden=\"true\">→</span>");
        }
    }
    body.push_str("</div>");
    body.push_str("<div class=\"mkinds\"><div class=\"mkind jdoc\"><div class=\"mkn\"><b>別</b> 要判断事項の一覧（設計資料とは別の資料）</div><div class=\"mkw\">審査や承認のとき</div><p>審査・承認で人が<b>決めないといけないこと</b>だけを、全工程で 1 つにまとめたもの。工程ごとに、音声の解説が付きます。決めることごとに、関わる概要の場所へのリンクがあります。</p><a href=\"/j/\">開く</a></div></div>");
    // 2. やりたいことから探す
    let mut tasks: Vec<(String, String)> = vec![("このシステムが<b>何のために</b>あり、<b>なぜ作ったか</b>を知りたい".into(), "/#system".into())];
    if s.context_map.is_some() {
        tasks.push(("業務の<b>コンテキスト</b>と、コンテキストどうしの<b>関係</b>を図で見たい".into(), "/s/strategy#design-point".into()));
    }
    if super::contracts::public(s).is_some_and(|c| !c.is_empty()) {
        tasks.push(("このシステムが<b>外部に何を公開しているか</b>（コマンド・API など）を知りたい".into(), "/s/strategy#sheet-public".into()));
    }
    if super::contracts::used(s).is_some_and(|c| !c.is_empty()) {
        tasks.push(("<b>外部のどの API やサービスを使っているか</b>を知りたい".into(), "/s/field#sheet-uses".into()));
    }
    if let Some(f) = s.flows.first() {
        tasks.push(("値がコンテキストからコンテキストへ<b>やり取りされる順番</b>を、再生して見たい".into(), format!("/s/strategy#k=flow:{}", f.value.id)));
    }
    if !s.features.is_empty() {
        tasks.push(("<b>機能の一覧</b>と、それぞれ<b>何のための機能か</b>を見たい".into(), "/s/feature#sheet-purposes".into()));
    }
    if s.models.iter().any(|d| d.value.aggregates.iter().any(|a| !a.states.is_empty())) {
        tasks.push(("業務のまとまり（集約）の<b>状態を、自分で動かして</b>確認したい".into(), detail_href("model", "main", "")));
    }
    if bundles.iter().any(|b| b == "verify") {
        tasks.push(("テストに<b>合格した証拠</b>を見たい".into(), "/s/verify".into()));
    }
    tasks.push(("審査・承認で、<b>自分が決めること</b>を知りたい".into(), "/#how".into()));
    tasks.push(("用語の<b>意味</b>を知りたい".into(), "どのページでも、点線の下線の付いた用語にマウスを載せると、意味が出ます".into()));
    let li: String = tasks
        .iter()
        .map(|(q, to)| if to.starts_with('/') { format!("<li><span class=\"mq\">{q}</span><a href=\"{to}\">ここへ</a></li>") } else { format!("<li><span class=\"mq\">{q}</span><span class=\"dim\">{}</span></li>", esc(to)) })
        .collect();
    body.push_str(&format!("<h2 id=\"map-tasks\">やりたいことから探す</h2><ul class=\"mtasks\">{li}</ul>"));
    // 3. 工程ごとの行き先
    body.push_str("<h2 id=\"map-stages\">工程ごとのページ一覧</h2><p class=\"lead2\">行が工程、列が資料の種類です。全文は、ページが分かれている所を全部並べています。</p><div class=\"scroll\"><table class=\"mstages\"><thead><tr><th>工程</th><th>人が決めること</th><th>概要（決まっていること・図）</th><th>全文</th><th>原文</th></tr></thead><tbody>");
    for b in &bundles {
        let Ok(v) = super::build(s, b) else { continue };
        let p = pct(b);
        let change = b.starts_with("change:");
        // 済んだ工程は、要判断事項の一覧から項目を除いているので、ここでも数えない
        let decide = if crate::signoff::evaluate(s, b, crate::cli::VERSION).status == crate::signoff::VALID { "決め終えた記録を見る".to_string() } else { format!("決めること {} 件", v.questions.len()) };
        let parts: String = detail_parts(s, &v).iter().map(|(k, l)| format!("<a href=\"{}\">{}</a>", detail_href(b, k, ""), esc(&super::head_of(l, 26)))).collect::<Vec<_>>().join("<br>");
        body.push_str(&format!(
            "<tr><th><a href=\"/{}/{p}\">{}</a><div class=\"dim\">{}</div></th><td><a href=\"/b/{p}\">{decide}</a></td><td>{}</td><td class=\"mparts\">{parts}</td><td><a href=\"/r/{p}\">原文</a><div class=\"dim\">ファイル {} 件</div></td></tr>",
            if change { "b" } else { "s" },
            esc(&bundle_name(b)),
            esc(purpose(b)),
            if change { "<span class=\"dim\">―</span>".to_string() } else { format!("<a href=\"/s/{p}\">概要</a>") },
            v.files.len()
        ));
    }
    body.push_str("</tbody></table></div>");
    body.push_str("<h2 id=\"map-other\">そのほか</h2><ul><li><a href=\"/v/\">AI の目視の結果</a>：sdh コマンドが読めない言語のファイルを、AI が読んで記録したもの</li><li>設計判断の記録（ADR）：本文の中の ADR- の番号から開きます</li></ul>");
    solo_page("資料の案内", &body)
}

/// 要判断事項の一覧（全工程を 1 つにまとめたもの）。工程ごとの要判断事項の一覧のページ（sections：工程と、そのページの HTML）から、本文と解説の台本を取り出して並べる。
/// 要判断事項の一覧は、審査・承認で人が決めることだけの資料で、設計資料（決まっていること）とは別の資料として扱う。
/// 工程ごとの台本の場所（id）は、工程の名前を頭に付けて分ける（field--q-1 など）。
pub fn combine_sheets(s: &Spec, sections: &[(String, String)]) -> String {
    use std::sync::LazyLock;
    static ID: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#" id="([^"]+)""#).expect("正規表現"));
    static HREF: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r##"href="#([^"]+)""##).expect("正規表現"));
    static GNAV: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"(?s)<nav class="gnav".*?</nav>"#).expect("正規表現"));
    static STEPS: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?s)<script>const STEPS=(.*?);const VOICES=(.*?);\n\(function").expect("正規表現"));
    static TARGET: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#""t":"([^"]*)""#).expect("正規表現"));
    let mut body = String::new();
    let mut scripts: Vec<String> = vec![];
    let mut player = String::new();
    let mut toc = String::new();
    let mut overview = String::new();
    let mut done_n = 0usize;
    for (b, page) in sections {
        let st = crate::signoff::evaluate(s, b, crate::cli::VERSION);
        let qn = super::build(s, b).map(|v| v.questions.len()).unwrap_or(0);
        // 審査・承認が有効な工程は、決め終えているので、項目と解説を出さない（何を決めたかは記録の YAML に残る）。
        // 失効した工程は、決め直すので、これまでどおり全部出す
        if st.status == crate::signoff::VALID {
            done_n += qn;
            let kind = crate::signoff::kind_text(&st.kind);
            let when = st.record.as_ref().map(|r| {
                let day: String = r.at.chars().take(10).collect();
                if r.by.is_empty() { day } else { format!("{day}・{}", r.by) }
            });
            let when = when.filter(|w| !w.is_empty()).map(|w| format!("（{}）", esc(&w))).unwrap_or_default();
            // 解説は、済んだ後も別のページで聞ける（台本があるとき）
            let listen = if STEPS.is_match(page) { format!("<a class=\"jplay\" href=\"/e/{}\">▶ この工程の解説を聞く</a>", pct(b)) } else { String::new() };
            body.push_str(&format!(
                "<section class=\"jsec done\" id=\"{}\"><div class=\"jsec-h\">{}{listen}</div><h2>{}</h2><p class=\"jdone\">この工程は{kind}が済んでいます{when}。決めたこと（{qn} 件）は、この要判断事項の一覧から除きました。{kind}の記録は <code>{}</code>、項目ごとの対処の記録は <code>{}</code> にあります。決まっている内容は<a href=\"/s/{}\">概要</a>にあります。仕様が変わって{kind}が失効すると、ここにまた出ます（前と同じ項目には、前の対処を添えます）。</p></section>",
                esc(b),
                signoff_tag(kind, &st.status),
                esc(&bundle_name(b)),
                esc(&crate::signoff::record_path(&st.kind, b)),
                esc(&crate::signoff::resolutions_path(b)),
                pct(b)
            ));
            toc.push_str(&format!("<li><a href=\"#{}\">{}（済み）</a></li>", esc(b), esc(&bundle_name(b))));
            overview.push_str(&format!("<a class=\"st ok\" href=\"#{}\">{}{}</a>", esc(b), esc(&bundle_name(b)), signoff_tag(kind, &st.status)));
            continue;
        }
        let main_start = page.find("<main>").map(|i| i + "<main>".len()).unwrap_or(0);
        let main_end = page.find("<footer>").unwrap_or(page.len());
        let mut sec = GNAV.replace_all(&page[main_start..main_end], "").into_owned();
        // 工程ごとのページの知らせにある「← 仕様の全体像」は、要判断事項の一覧の中では要らない（知らせが空になれば、知らせごと除く）
        sec = sec.replace("<a href=\"/\">← 仕様の全体像</a>　", "").replace("<a href=\"/\">← 仕様の全体像</a>", "").replace("<div class=\"notice\"></div>", "");
        sec = sec.replace("<p class=\"amount\">このページ：", "<p class=\"amount\">この工程の部分：");
        // 見出しを 1 段ずつ下げる（ページの見出しが、要判断事項の一覧の中の工程の見出しになる）
        for (a, z) in [("<h3", "<h4"), ("</h3>", "</h4>"), ("<h2", "<h3"), ("</h2>", "</h3>"), ("<h1", "<h2"), ("</h1>", "</h2>")] {
            sec = sec.replace(a, z);
        }
        sec = ID.replace_all(&sec, |c: &regex::Captures| format!(" id=\"{b}--{}\"", &c[1])).into_owned();
        sec = HREF.replace_all(&sec, |c: &regex::Captures| if c[1].starts_with("k=") { c[0].to_string() } else { format!("href=\"#{b}--{}\"", &c[1]) }).into_owned();
        let how = crate::signoff::kind_text(&st.kind);
        let mut listen = String::new();
        if let Some(c) = STEPS.captures(page) {
            let steps = TARGET.replace_all(&c[1], |m: &regex::Captures| format!("\"t\":\"{b}--{}\"", &m[1])).into_owned();
            scripts.push(format!("{}:{{\"s\":{steps},\"v\":{}}}", json_str(b), &c[2]));
            listen = format!("<button type=\"button\" class=\"jplay\" data-b=\"{}\">▶ この工程の解説を聞く</button>", esc(b));
            if player.is_empty()
                && let (Some(a), Some(z)) = (page.find("<div id=\"pl\""), page.find("<script>const STEPS="))
            {
                player = page[a..z].to_string();
            }
        }
        body.push_str(&format!("<section class=\"jsec\" id=\"{}\"><div class=\"jsec-h\">{}{listen}</div>{sec}</section>", esc(b), signoff_tag(how, &st.status)));
        toc.push_str(&format!("<li><a href=\"#{}\">{}（{qn} 件）</a></li>", esc(b), esc(&bundle_name(b))));
        overview.push_str(&format!("<a class=\"st {}\" href=\"#{}\">{}{}<span class=\"st-w\">決めること {qn} 件</span></a>", if st.status == crate::signoff::STALE { "stale" } else { "none" }, esc(b), esc(&bundle_name(b)), signoff_tag(how, &st.status)));
    }
    let total: usize = sections.iter().map(|(b, _)| super::build(s, b).map(|v| v.questions.len()).unwrap_or(0)).sum::<usize>() - done_n;
    let done = if done_n > 0 { format!("。審査・承認が済んだ工程の {done_n} 件は除いています") } else { String::new() };
    let head = format!(
        "{}<h1 id=\"top\">要判断事項の一覧<span class=\"sub\">審査・承認で、人が決めること（全工程）</span></h1><p class=\"lead2\">工程ごとに、sdh コマンドの規則が見つけた「人が決めること」だけを並べています（全部で {total} 件{done}）。決まっていること（設計の内容）は、別の資料の設計資料にあります。工程は前から順に記録します。</p><div class=\"stages\">{}</div>",
        gnav("", Here::Sheet),
        overview
    );
    let has_player = !scripts.is_empty();
    let script = if has_player {
        format!(
            "<script>let STEPS=[],VOICES={{}};const SCRIPTS={{{}}};{JS}\nfunction use(b){{const x=SCRIPTS[b];if(!x)return;window.sdhPlayer.reset();STEPS=x.s;VOICES=x.v;}}\nconst first=Object.keys(SCRIPTS)[0];use(first);document.querySelectorAll('.jplay[data-b]').forEach(e=>e.addEventListener('click',()=>{{use(e.dataset.b);document.getElementById('pl-start').click();}}));</script>",
            scripts.join(",")
        )
    } else {
        String::new()
    };
    format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>要判断事項の一覧</title><style>{CSS}{FIG_CSS}</style></head><body{}><div class=\"layout\"><nav class=\"toc\"><div class=\"tt\">工程</div><ol>{toc}</ol></nav><main>{head}{body}\
<footer>sdh が YAML と記録から機械的に作成</footer></main></div>{player}{script}<script>{OPEN_JS}{FIG_JS}{DONE_JS}</script></body></html>\n",
        if has_player { " class=\"has-player\"" } else { "" }
    )
}

/// 同じ項目（規則と場所が同じ）に、前にどう対処したか（spec/resolutions/）。新しい順に 3 件まで出す。
fn past_resolutions(past: &crate::signoff::Resolutions, q: &super::Question) -> String {
    let rs = past.of(&crate::signoff::resolution_key(q.rule, &q.target));
    if rs.is_empty() {
        return String::new();
    }
    let li: String = rs
        .iter()
        .rev()
        .take(3)
        .map(|r| {
            let day: String = r.at.chars().take(10).collect();
            let note = if r.note.is_empty() { "（理由の記録なし）".to_string() } else { format!("：{}", esc(&r.note)) };
            format!("<li><b>{}</b>（{}・{}）{note}</li>", crate::signoff::how_text(&r.how), esc(&day), esc(&r.by))
        })
        .collect();
    let more = if rs.len() > 3 { format!("<li class=\"dim\">ほかに {} 件（{}）</li>", rs.len() - 3, esc(&crate::signoff::resolutions_path(&past.bundle))) } else { String::new() };
    format!("<div class=\"qpast\"><b>前にも出た項目です。前の対処</b><ul>{li}{more}</ul></div>")
}

/// 要判断事項の一覧の中の、外した項目（済んだ工程の <工程>--<場所>）を指すリンクで開いたときは、その工程の部分へ移る。
const DONE_JS: &str = "(function(){function go(){const h=decodeURIComponent(location.hash.slice(1));if(!h||document.getElementById(h))return;const i=h.indexOf('--');const e=i>0&&document.getElementById(h.slice(0,i));if(e)e.scrollIntoView();}window.addEventListener('hashchange',go);go();})();";

/// 工程ごとの要判断事項の一覧を指すリンク（/b/<工程>、/b/<工程>#<場所>）を、要判断事項の一覧（全工程）の中の場所へ置き換える。変更要求の解説は別のページのまま。
pub fn sheet_links(html: &str, bundles: &[String]) -> String {
    let mut h = html.to_string();
    for b in bundles.iter().filter(|b| !b.contains(':')) {
        let p = pct(b);
        h = h.replace(&format!("href=\"/b/{p}#"), &format!("href=\"/j/#{b}--")).replace(&format!("href=\"/b/{p}\""), &format!("href=\"/j/#{b}\""));
    }
    h
}

/// 目次の無い 1 段のページ（一覧・要チェック項目）。
fn solo_page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><style>{CSS}{FIG_CSS}td.bad{{color:var(--bad,#c0392b);font-weight:600}}</style></head><body><main class=\"solo\">{body}<footer>sdh explain</footer></main><script>{FIG_JS}</script></body></html>\n",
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

/// エスケープを戻す（本文の文字を取り出すため）。
pub(super) fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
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

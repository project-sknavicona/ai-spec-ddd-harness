//! 工程成果物の見せ方：工程成果物を人が読む形にする（sdh explain の本文と要チェック項目のページ、sdh examine・sdh approve の要チェック項目）。
//!
//! 入力は spec/ の YAML だけ（変更要求の規則 C2 だけは、影響範囲の「たどれない部分」を求めるためにコードの観測も使う）。
//! プロジェクトごとの知識は持たない。同じ入力なら同じ出力（AI を呼ばない）。
//!   - HTML（html.rs）：YAML の中身を、形式ごとの決まった図・表に起こす。値は YAML に書かれたものだけで、要約や言い換えはしない。
//!     YAML のコメントは「補足：…」として、その要素の隣に出す（読む人に YAML を意識させないよう、出どころは書かない）。
//!   - 要チェック項目：仕様の形式の上で決まる規則から作り、文言は規則ごとに固定。本文とは別のページに出し、各項目から本文の該当する場所へ移れる。
//!   - 解説（explain.rs）：AI が書いた解説の台本（.sdh/explain/<工程成果物>.yaml）を受け取り、本文の場所を指しながら読み上げる再生の仕組みを付ける。
//!     台本の中身は sdh コマンドが作らない。sdh コマンドは、台本が指す場所が本文にあるかなどの形だけを確かめる。
//!
//! 規則で見つけられない意味の上の問題は、ここでは問わない（AI レビュアーの役目）。

mod diff;
mod explain;
mod html;

pub use explain::{DIR as EXPLAIN_DIR, Explain, VoiceJob, audio_name, load_explain, mascot, parse_explain, script_path, voice_jobs};

use std::collections::{BTreeMap, BTreeSet};

use crate::signoff;
use crate::spec::Spec;
use crate::util::{join, sha256_hex};
use crate::yaml;

pub use html::{IndexRow, Rendered, bundle_name, checks_page, index_page, page, render, targets, with_notice};
pub use html::{escape as html_escape, pct as url_path};

// 01 の P7「人が決めることの基準」の 4 つの種類。
pub const P7_OUTSIDE: &str = "正解が仕様とコードの外にある";
pub const P7_CHOICE: &str = "正しい案が複数あって、選ぶ";
pub const P7_UNOBSERVED: &str = "sdh コマンドが検査していない部分を、人が判断する";
pub const P7_RULER: &str = "物差しそのものを変える";

/// 人に決めてもらう問い。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Question {
    /// 規則の名前（F1 など）
    pub rule: &'static str,
    /// P7 の種類
    pub kind: &'static str,
    /// 問い。`…` で囲んだ部分はコードとして出す
    pub title: String,
    /// 勧める案（規則ごとに固定の文言）
    pub advice: String,
    /// 根拠（見出しと値）。値は YAML に書かれたもの
    pub evidence: Vec<(String, String)>,
    /// 一覧の根拠（項目と、その理由）
    pub items: Vec<(String, String)>,
    /// YAML のどこから来たか
    pub place: String,
    /// 本文の中の、この問いに当たる場所（HTML の id）
    pub target: String,
}

/// 工程成果物の表示。
#[derive(Debug, Clone, Default)]
pub struct View {
    pub bundle: String,
    pub questions: Vec<Question>,
    /// 規則をまだ持たない工程成果物か
    pub no_rules: bool,
    /// 工程成果物のファイル（パス・中身）
    pub files: Vec<(String, String)>,
}

/// 工程成果物の表示を作る。
pub fn build(s: &Spec, bundle: &str) -> Result<View, String> {
    let (st, id) = signoff::parse(bundle)?;
    let mut files = vec![];
    for f in signoff::files(s, bundle)? {
        let text = std::fs::read_to_string(join(&s.root, &f)).map_err(|e| format!("{f} を読めません: {e}"))?;
        files.push((f, text));
    }
    let (questions, no_rules) = match st.name {
        "field" => (rules_field(s), false),
        "strategy" => (rules_strategy(s), false),
        "change" => (rules_change(s, &id)?, false),
        _ => (vec![], true),
    };
    Ok(View { bundle: bundle.to_string(), questions, no_rules, files })
}

// ---------------------------------------------------------------- 視野の規則

fn rules_field(s: &Spec) -> Vec<Question> {
    let Some(d) = &s.field else { return vec![] };
    let f = &d.value;
    let code = f.code.clone().unwrap_or_default();
    let maps = &code.contexts;
    let mut qs = vec![];

    // F1：含める範囲の最上位のフォルダーに、コンテキストへの対応が 1 つも無い（未観測になる）
    for inc in &code.include {
        let root = top(inc);
        if !maps.iter().any(|m| top(&m.r#match) == root) {
            qs.push(Question {
                rule: "F1",
                kind: P7_UNOBSERVED,
                title: format!("検査の対象に含めたフォルダー `{inc}` は、どのコンテキストにも割り当てていないので、未観測になります。"),
                advice: "意図どおりなら、視野外（out_of_field）に理由を書く。sdh コマンドに検査させるなら、コンテキストへの割り当て（code.contexts）を追加する。".into(),
                evidence: vec![("含める".into(), inc.clone()), ("対応".into(), "なし".into())],
                place: "code.include".into(),
                target: "field-scope".into(),
                ..Default::default()
            });
        }
    }

    // F2：検査するコンテキストに、フォルダーの割り当てが無い。割り当てがあるのに、検査するコンテキストに無い
    for c in &f.contexts {
        if !maps.iter().any(|m| &m.context == c) {
            qs.push(Question {
                rule: "F2",
                kind: P7_UNOBSERVED,
                title: format!("コンテキスト `{c}` に割り当てたフォルダーがありません。このコンテキストのコードは検査されません。"),
                advice: "コードがまだ無いなら、このままでよい。あるなら、フォルダーを割り当てる。".into(),
                evidence: vec![("コンテキスト".into(), c.clone())],
                place: "contexts".into(),
                target: format!("field-row-{}", c),
                ..Default::default()
            });
        }
    }
    let listed: BTreeSet<&String> = f.contexts.iter().collect();
    let mapped: BTreeSet<&String> = maps.iter().map(|m| &m.context).collect();
    for c in mapped.difference(&listed) {
        qs.push(Question {
            rule: "F2",
            kind: P7_UNOBSERVED,
            title: format!("フォルダーを割り当てたコンテキスト `{c}` が、検査するコンテキスト（contexts）に入っていません。"),
            advice: "検査するなら contexts に追加する。検査しないなら割り当てを消す。".into(),
            evidence: vec![("コンテキスト".into(), (*c).clone())],
            place: "code.contexts".into(),
            target: format!("field-row-{}", c),
            ..Default::default()
        });
    }

    // F3：対応の場所の形が、多数派の形と違う（コンテキスト名・層名と同じフォルダー名を置き換えて比べる）
    if maps.len() >= 3 {
        let shape = |m: &crate::spec::CodeContext| -> String {
            m.r#match
                .split('/')
                .map(|seg| {
                    if seg == m.context {
                        "{コンテキスト}"
                    } else if seg == m.layer {
                        "{層}"
                    } else {
                        seg
                    }
                })
                .collect::<Vec<_>>()
                .join("/")
        };
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for m in maps {
            *counts.entry(shape(m)).or_default() += 1;
        }
        let (main, n) = counts.iter().max_by_key(|(_, n)| **n).map(|(k, n)| (k.clone(), *n)).unwrap_or_default();
        if n * 2 > maps.len() {
            for (mi, m) in maps.iter().enumerate().filter(|(_, m)| shape(m) != main) {
                qs.push(Question {
                    rule: "F3",
                    kind: P7_CHOICE,
                    title: format!("`{}` は、ほかの割り当て（`{main}`）と形が違います。{} の {} として扱われます。", m.r#match, m.context, m.layer),
                    advice: "意図した置き場所なら、このままでよい。".into(),
                    evidence: vec![
                        ("この対応".into(), format!("{} → {} / {}", m.r#match, m.context, m.layer)),
                        ("ほかの形".into(), format!("{main}（{n} 件）")),
                    ],
                    place: "code.contexts".into(),
                    target: format!("field-map-{}", mi + 1),
                    ..Default::default()
                });
            }
        }
    }

    // F4：sdh コマンドが読めず、AI の目視に任せる言語
    for r in code.readers.iter().filter(|r| r.by == "visual") {
        let ext = r.extensions.join("・");
        qs.push(Question {
            rule: "F4",
            kind: P7_UNOBSERVED,
            title: format!("{}（{ext}）は、sdh コマンドが解析できないので、AI が読みます（目視）。", r.lang),
            advice: "AI が読み取った結果（.sdh/visual/）を、人が読める範囲で確認する。".into(),
            evidence: vec![("言語".into(), r.lang.clone()), ("拡張子".into(), ext)],
            place: "code.readers".into(),
            target: format!("field-reader-{}", r.lang),
            ..Default::default()
        });
    }

    // F5：組み込みの法則を使わない
    if !f.laws.iter().any(|l| l.starts_with("builtin/")) {
        qs.push(Question {
            rule: "F5",
            kind: P7_RULER,
            title: "組み込みの法則（builtin/*）を使いません。".into(),
            advice: "使わない理由を書く。理由が無ければ builtin/* を追加する。".into(),
            evidence: vec![("laws".into(), if f.laws.is_empty() { "なし".into() } else { f.laws.join(", ") })],
            place: "laws".into(),
            target: "field-laws".into(),
            ..Default::default()
        });
    }

    // F6：視野外。sdh コマンドは確かめず、エラーも警告も出さないので、まとめて引き受けてもらう
    if !f.out_of_field.is_empty() {
        qs.push(Question {
            rule: "F6",
            kind: P7_UNOBSERVED,
            title: format!("次の {} 件は、sdh コマンドが検査しません。検査しないまま進めてよいですか。", f.out_of_field.len()),
            advice: "それぞれの理由に、代わりにどこで確認するかが書かれているかを見る。".into(),
            items: f.out_of_field.iter().map(|o| (o.item.clone(), o.reason.clone())).collect(),
            place: "out_of_field".into(),
            target: "field-out".into(),
            ..Default::default()
        });
    }
    qs
}

/// パターンの最上位のフォルダー。
fn top(p: &str) -> &str {
    p.split('/').next().unwrap_or("")
}

// ---------------------------------------------------------------- 戦略設計の規則

fn rules_strategy(s: &Spec) -> Vec<Question> {
    let mut qs = vec![];
    let (ctxs, rels) = match &s.context_map {
        Some(d) => (d.value.contexts.clone(), d.value.relations.clone()),
        None => (vec![], vec![]),
    };

    // S1：コンテキストが 2 つ以上あるのに、関係が無い。S2：どの関係にも出てこないコンテキスト
    if ctxs.len() >= 2 && rels.is_empty() {
        qs.push(Question {
            rule: "S1",
            kind: P7_CHOICE,
            title: format!("{} つのコンテキストの間に、関係が 1 つもありません。互いに独立でよいですか。", ctxs.len()),
            advice: "独立でないなら、関係（上流・下流・型・通る値）を書く。関係が無いと、コンテキストをまたぐずれを sdh コマンドが検査できない。".into(),
            evidence: vec![("コンテキスト".into(), ctxs.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", "))],
            place: "relations".into(),
            target: "cm-map".into(),
            ..Default::default()
        });
    } else if !rels.is_empty() {
        let used: BTreeSet<&str> = rels.iter().flat_map(|r| [r.upstream.as_str(), r.downstream.as_str()]).collect();
        for c in ctxs.iter().filter(|c| !used.contains(c.name.as_str())) {
            qs.push(Question {
                rule: "S2",
                kind: P7_CHOICE,
                title: format!("コンテキスト `{}` は、どの関係にも出てきません。ほかと独立でよいですか。", c.name),
                advice: "独立でないなら、関係を書く。".into(),
                evidence: vec![("コンテキスト".into(), format!("{}：{}", c.name, c.title))],
                place: "relations".into(),
                target: format!("cm-ctx-{}", c.name),
                ..Default::default()
            });
        }
    }

    // S3：値の規約が変わる変換
    for r in &rels {
        for t in &r.translations {
            let keys: BTreeSet<&String> = t.from.keys().chain(t.to.keys()).collect();
            let diff: Vec<&String> = keys.into_iter().filter(|k| t.from.get(*k) != t.to.get(*k)).collect();
            if diff.is_empty() {
                continue;
            }
            let names: Vec<&str> = diff.iter().map(|k| k.as_str()).collect();
            let mut ev: Vec<(String, String)> = diff
                .iter()
                .map(|k| ((*k).clone(), format!("{} → {}", t.from.get(*k).map_or("―", |v| v), t.to.get(*k).map_or("―", |v| v))))
                .collect();
            ev.push(("理由".into(), or_none(&t.rationale)));
            if !t.basis.is_empty() {
                ev.push(("根拠".into(), crate::spec::basis_text(&t.basis)));
            }
            qs.push(Question {
                rule: "S3",
                kind: P7_OUTSIDE,
                title: format!("{} → {} で、{} の {} が変わります（{}）。この変換でよいですか。", r.upstream, r.downstream, t.value, names.join("・"), t.id),
                advice: "理由が業務の事情（相手の仕様・法令・契約）として正しいかを確認する。".into(),
                evidence: ev,
                place: format!("relations の {} の translations", r.id),
                target: format!("tr-{}", t.id),
                ..Default::default()
            });
        }
    }

    // S4：流れの通しの約束（物差し）
    for d in &s.flows {
        let fl = &d.value;
        for p in &fl.end_to_end {
            qs.push(Question {
                rule: "S4",
                kind: P7_RULER,
                title: format!("流れ {}（{}）の通しの約束 {}：「{}」でよいですか。", fl.id, fl.title, p.id, p.statement),
                advice: "許容差と理由が、業務の約束として正しいかを確認する。".into(),
                evidence: vec![
                    ("許容差".into(), num(p.tolerance)),
                    ("理由".into(), or_none(&p.rationale)),
                    ("道筋".into(), fl.steps.iter().map(|s| s.context.as_str()).collect::<Vec<_>>().join(" → ")),
                ],
                place: d.path.clone(),
                target: format!("e2e-{}", p.id),
                ..Default::default()
            });
        }
    }

    // S6：同じ言葉が、コンテキストによって違う意味になる
    if let Some(g) = &s.glossary {
        for t in g.value.terms.iter().filter(|t| t.meanings.len() >= 2) {
            qs.push(Question {
                rule: "S6",
                kind: P7_CHOICE,
                title: format!("「{}」は、{} つのコンテキストで意味が違います。この区別でよいですか。", t.term, t.meanings.len()),
                advice: "違いが業務の実態どおりかを確認する。".into(),
                evidence: t.meanings.iter().map(|m| (m.context.clone(), m.definition.clone())).collect(),
                place: g.path.clone(),
                target: format!("term-{}", t.term),
                ..Default::default()
            });
        }
    }
    qs
}

// ---------------------------------------------------------------- 変更要求の規則

/// 原因の種類の、人が読む形（閉じた語彙に無い値は、そのまま出す）。
pub(crate) fn cause_label(cause: &str) -> String {
    match cause {
        crate::spec::CAUSE_ENVIRONMENT => "environment（環境の変化）".into(),
        crate::spec::CAUSE_LEARNING => "learning（学習）".into(),
        crate::spec::CAUSE_CORRECTION => "correction（初期の要求定義の不備の訂正）".into(),
        x => x.to_string(),
    }
}

/// 要素が物差し（通しの約束・法則・コンテキスト）なら、その種類を返す。
fn ruler_kind(s: &Spec, el: &str) -> Option<&'static str> {
    if s.flows.iter().any(|f| f.value.end_to_end.iter().any(|e| e.id == el)) {
        return Some("通しの約束");
    }
    if s.laws.as_ref().is_some_and(|l| l.value.laws.iter().any(|x| x.id == el)) {
        return Some("法則");
    }
    if s.context_map.as_ref().is_some_and(|c| c.value.contexts.iter().any(|x| x.name == el)) {
        return Some("コンテキスト");
    }
    None
}

fn rules_change(s: &Spec, id: &str) -> Result<Vec<Question>, String> {
    let Some(d) = s.changes.iter().rfind(|d| d.value.id == id) else {
        return Err(format!("変更要求 {id} がありません"));
    };
    let c = &d.value;
    let target = format!("chg-{}", c.id);
    let mut qs = vec![];

    // C1：影響する要素に、物差し（通しの約束・法則・コンテキスト）がある
    let rulers: Vec<(String, String)> = c.affects.iter().filter_map(|a| ruler_kind(s, a).map(|k| (a.clone(), k.to_string()))).collect();
    if !rulers.is_empty() {
        qs.push(Question {
            rule: "C1",
            kind: P7_RULER,
            title: format!("この変更は、判定の物差し（通しの約束・法則・コンテキスト）を {} 件変えます。", rulers.len()),
            advice: "物差しを変えると、これまでの合否が変わる。変える理由が出典にあるかと、`sdh impact` が出す見直し始める工程から確認し直すことを確かめる。".into(),
            items: rulers,
            place: "affects".into(),
            target: target.clone(),
            ..Default::default()
        });
    }

    // C2：影響範囲に、たどれない部分がある
    let im = crate::impact::observe_and_compute(s, crate::cli::VERSION, crate::impact::Origin::Id(&c.id))?;
    if !im.untraceable.is_empty() {
        qs.push(Question {
            rule: "C2",
            kind: P7_UNOBSERVED,
            title: format!("影響範囲に、たどれない部分が {} 件あります。影響が無いとは言えないまま進めてよいですか。", im.untraceable.len()),
            advice: "それぞれについて、この変更の影響を代わりにどこで確認するかを決める。".into(),
            items: im.untraceable.iter().map(|u| (u.clone(), String::new())).collect(),
            place: "affects".into(),
            target: target.clone(),
            ..Default::default()
        });
    }

    // C3：縮小・削除
    let word = match c.kind.as_str() {
        "shrink" => "縮小",
        "remove" => "削除",
        _ => "",
    };
    if !word.is_empty() {
        qs.push(Question {
            rule: "C3",
            kind: P7_OUTSIDE,
            title: format!("この変更は、稼働中の仕様を{word}します（kind: {}）。", c.kind),
            advice: "いま使っている利用者やほかのシステムが残っていないかを、仕様とコードの外（運用の記録・契約）で確認する。".into(),
            evidence: vec![("影響する要素".into(), c.affects.join("・")), ("理由".into(), or_none(&c.rationale))],
            place: "kind".into(),
            target: target.clone(),
            ..Default::default()
        });
    }

    // C4：原因の種類が書かれていない
    if c.cause.is_empty() {
        qs.push(Question {
            rule: "C4",
            kind: P7_OUTSIDE,
            title: "原因の種類（cause）が書かれていません。".into(),
            advice: "出典から、environment（環境の変化）・learning（学習）・correction（初期の要求定義の不備の訂正）のどれかを決めて書く。".into(),
            evidence: vec![("出典".into(), c.sources.join("・"))],
            place: "cause".into(),
            target,
            ..Default::default()
        });
    }
    Ok(qs)
}

fn or_none(s: &str) -> String {
    if s.is_empty() { "（無い）".into() } else { s.to_string() }
}

fn num(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") }
}

// ---------------------------------------------------------------- 要チェック項目（端末に出す形）

/// 要チェック項目の見出しの行（指紋に使う。形を変えると、台本の指紋がすべて変わる）。
fn text(v: &View) -> String {
    let mut o = format!("{} の審査・承認で決めること：{} 件\n", v.bundle, v.questions.len());
    if v.no_rules {
        o.push_str(&format!("（{} の要チェック項目を見つける規則は、まだありません）\n", v.bundle));
    }
    o.push_str(&checks_text(v));
    o
}

/// 要チェック項目を、審査・承認の端末に出す形にする（sdh examine・sdh approve）。
pub fn checks_text(v: &View) -> String {
    let mut o = String::new();
    for (i, q) in v.questions.iter().enumerate() {
        o.push_str(&format!("\n{}. {}\n", i + 1, q.title));
        for (k, val) in &q.evidence {
            o.push_str(&format!("   {k}: {val}\n"));
        }
        for (item, _) in &q.items {
            o.push_str(&format!("   - {item}\n"));
        }
        o.push_str(&format!("   勧める案：{}\n", q.advice));
    }
    o
}

/// 表示の指紋（問いと、工程成果物のファイルの中身から作る）。
pub fn fingerprint(v: &View) -> String {
    let mut b = text(v);
    for (p, t) in &v.files {
        b.push_str(p);
        b.push('\n');
        b.push_str(t);
    }
    sha256_hex(b.as_bytes())[..16].to_string()
}

/// YAML の行の直前に続くコメント行と、その行の行末のコメント。
pub(crate) fn notes(lines: &[&str], line: usize) -> Vec<String> {
    let mut out = vec![];
    if line == 0 || line > lines.len() {
        return out;
    }
    let mut i = line as isize - 2;
    while i >= 0 && lines[i as usize].trim_start().starts_with('#') {
        out.insert(0, lines[i as usize].trim_start().trim_start_matches('#').trim().to_string());
        i -= 1;
    }
    if let Some(c) = trailing_comment(lines[line - 1]) {
        out.push(c);
    }
    out
}

/// 行末のコメント（引用符の外の「 #」から後ろ）。
fn trailing_comment(l: &str) -> Option<String> {
    if l.trim_start().starts_with('#') {
        return None;
    }
    let (mut sq, mut dq) = (false, false);
    let mut prev = ' ';
    for (i, c) in l.char_indices() {
        match c {
            '\'' if !dq => sq = !sq,
            '"' if !sq => dq = !dq,
            '#' if !sq && !dq && prev.is_whitespace() => return Some(l[i + 1..].trim().to_string()),
            _ => {}
        }
        prev = c;
    }
    None
}

/// 工程成果物のファイルを YAML の木として読む（Markdown などは None）。
pub(crate) fn parse_yaml(path: &str, text: &str) -> Option<yaml::Node> {
    if !(path.ends_with(".yaml") || path.ends_with(".yml")) {
        return None;
    }
    yaml::parse(text).ok().flatten()
}

#[cfg(test)]
mod tests;

/// 工程成果物の解説の台本の状態。
#[derive(Debug, Clone)]
pub enum ScriptState {
    /// 台本が無い
    None,
    /// 台本があり、形も指紋も合っている
    Ok(Explain),
    /// 台本に問題がある（古い、指す場所が無い、など）
    Problems(Vec<String>),
}

/// 工程成果物の解説の台本を読み、今の本文と合っているかを確かめる。
pub fn script_state(s: &Spec, bundle: &str) -> ScriptState {
    let p = script_path(&s.root, bundle);
    if !p.is_file() {
        return ScriptState::None;
    }
    let v = match build(s, bundle) {
        Ok(v) => v,
        Err(e) => return ScriptState::Problems(vec![e]),
    };
    let text = match std::fs::read_to_string(&p) {
        Ok(t) => t,
        Err(e) => return ScriptState::Problems(vec![format!("{} を読めません: {e}", p.display())]),
    };
    // 基点（base）があれば、変わる前と後の印も指せる
    let base = explain::script_base(&text);
    let ids = match targets_with_base(s, &v, &base) {
        Ok(t) => t.into_iter().map(|(id, _)| id).collect(),
        Err(e) => return ScriptState::Problems(vec![e]),
    };
    match parse_explain(&text, &v.bundle, &fingerprint(&v), &ids) {
        Ok(e) => {
            // 立ち絵の画像は、リポジトリに置いてあること
            let missing: Vec<String> = e
                .voices
                .iter()
                .filter(|(_, x)| !x.image.is_empty() && !x.image.starts_with("sdh:") && !join(&s.root, &x.image).is_file())
                .map(|(k, x)| format!("voices の {k} の image {} がありません", x.image))
                .collect();
            if missing.is_empty() { ScriptState::Ok(e) } else { ScriptState::Problems(missing) }
        }
        Err(errs) => ScriptState::Problems(errs),
    }
}

/// 基点の本文（基点の仕様から、今の工程成果物と同じファイルを取り出して作る）。
fn base_view(s: &Spec, v: &View, base_ref: &str) -> Result<(Spec, View, crate::check::TempDir), String> {
    let dir = crate::check::snapshot(&s.root, base_ref)?;
    let (sb, _) = crate::spec::load(dir.path()).map_err(|e| format!("基点 {base_ref} の仕様を読めません: {e}"))?;
    let mut files = vec![];
    for (p, _) in &v.files {
        if let Ok(t) = std::fs::read_to_string(join(dir.path(), p)) {
            files.push((p.clone(), t));
        }
    }
    let vb = View { bundle: v.bundle.clone(), questions: vec![], no_rules: v.no_rules, files };
    Ok((sb, vb, dir))
}

/// 基点（base）と見比べた本文。base が空なら、ふつうの本文。
pub fn render_with_base(s: &Spec, v: &View, base_ref: &str, ex: Option<&Explain>) -> Result<Rendered, String> {
    let now = render(s, v, ex);
    if base_ref.is_empty() {
        return Ok(now);
    }
    let (sb, vb, _dir) = base_view(s, v, base_ref)?;
    let base = render(&sb, &vb, None);
    let d = diff::mark(&now.html, &base.html, &now.targets, &base.targets, base_ref);
    let mut targets = now.targets;
    targets.extend(diff::extra_targets(&d));
    let changes = Some((d.added.len(), d.changed.len(), d.removed.len()));
    Ok(Rendered { html: d.html, targets, changes })
}

/// 台本が指せる場所（base があれば、変わる前と後の印も含む）。
pub fn targets_with_base(s: &Spec, v: &View, base_ref: &str) -> Result<Vec<(String, String)>, String> {
    if base_ref.is_empty() {
        return Ok(targets(s, v));
    }
    Ok(render_with_base(s, v, base_ref, None)?.targets)
}

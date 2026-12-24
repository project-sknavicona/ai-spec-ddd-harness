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
mod contracts;
mod explain;
mod guide;
mod workflow;
pub use guide::guide_html;
pub use html::signoff_tag;
mod html;
mod interact;
mod point;
mod search;
mod storyfig;
mod idtips;
pub use idtips::id_tips;
pub use search::{Entry as SearchEntry, entries as search_entries, index_js as search_index_js};
pub use point::system_overview;
pub use html::{combine_sheets, render_map, sheet_links, why_box};
pub use interact::fig_jobs;
pub use storyfig::{story_figure, story_page_shell, tested_text};

pub use explain::{DIR as EXPLAIN_DIR, Explain, VoiceJob, audio_name, estimate_seconds, load_explain, mascot, parse_explain, script_path, voice_jobs};

use std::collections::{BTreeMap, BTreeSet};

use crate::signoff;
use crate::spec::Spec;
use crate::util::{join, sha256_hex};
use crate::yaml;

pub use html::{IndexInfo, IndexRow, Rendered, bundle_name, checks_page, detail_href, detail_parts, index_page, page, part_of, render, render_adr, render_design, render_detail, render_raw, render_visual, targets, text_len, text_len_all, with_no, with_notice};
pub use html::{escape as html_escape, pct as url_path};

// 01 の P7「人が決めることの基準」の 4 つの種類。
pub const P7_OUTSIDE: &str = "正解が仕様とコードの外にある";
pub const P7_CHOICE: &str = "正しい案が複数あって、選ぶ";
pub const P7_UNOBSERVED: &str = "sdh コマンドが検査していない部分を、人が判断する";
pub const P7_RULER: &str = "判定の基準そのものを変える";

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
    /// 判断の材料のページ（見出しと、サーバーの場所）。設計判断の記録や、AI の目視の結果など
    pub links: Vec<(String, String)>,
}

/// 規則が見つけたことを、決めずに放っておくと何が起きるか（要判断事項の一覧に出す。人が、なぜそれを決めるのかをつかめるように）。
pub fn impact(rule: &str) -> &'static str {
    match rule {
        "F1" => "そのフォルダーのコードは検査されません。違反があっても、sdh コマンドは何も報告しません。",
        "F2" => "そのコンテキストのコードは検査されないか、検査の結果に出てきません。",
        "F3" => "意図と違うコンテキスト・層のコードとして検査され、違反を見逃すか、違反でないものが違反と出ます。",
        "F4" => "AI の読み取りに誤りがあっても、sdh コマンドでは見つかりません。",
        "F5" => "sdh に組み込みの法則（層の向きなど）での検査が行われません。",
        "F6" => "これらに問題があっても、sdh コマンドは何も報告しません。代わりの確認方法が無ければ、誰も確認しません。",
        "F7" => "検査対象外の欄に書いたルールは、仕様のルールとして検索できず、変えたときにも sdh コマンドは通知しません。",
        "S1" | "S2" => "コンテキストをまたぐ値のずれを、sdh コマンドが検査できません。",
        "S3" => "値の書き方が変わる所で、端数や単位のずれが起きても、その理由が正しいかを誰も確認していません。",
        "S4" => "約束が業務の事情と違っていても、その約束どおりに作られ、テストも通ってしまいます。",
        "S5" => "またがない値のルールが流れとして書かれ、コンテキストの中のルール（不変条件・方針）として探せません。",
        "S6" => "同じ用語を違う意味で使っていることに気付かず、コンテキストの間で取り違えます。",
        "M1" | "R1" => "理由が無いので、後で変えてよいかを判断できません。",
        "M2" | "R4" => "共通の理由では説明できないルールが、理由を確認しないまま残ります。",
        "M3" => "これから書くコードが、意図しない手本と同じになってしまいます。",
        "M4" | "R6" => "共通の理由が誤っていると、それで決めた要素が、まとめて誤ったまま残ります。",
        "F8" => "外部の API が変わったときに、このシステムのどこが動かなくなるかを調べられません。",
        "S9" => "公開しているものと知らずに変えて、使っている人やプログラムを止めてしまうおそれがあります。",
        "S8" | "R9" => "何のために作ったかが残らないので、あとで機能を追加する・変える・やめるときに、判断の根拠がありません。目的と合わなくなった機能が残り続け、仕様が陳腐化します。",
        "S7" => "コンテキストの分け方や関係の向きが業務と合っていないと、用語の意味が混ざったまま、それに合わせたコードが検査を通ります。",
        "M5" | "R8" => "共通の理由でまとめて決めた要素の補足に書かれた別の決定は、1 件ずつ確認しないと、誰も確認しないまま承認されます。",
        "R7" => "広い権限や秘密の扱いを含む要求が、まとめて決めた要求の中にあるため、1 件ずつ確認しないと、誰も見ないまま承認されます。",
        "V6" => "合否が、どのコードで、いつ、どこで作られた結果かを確認できません。",
        "R2" => "その要求はテストで確認できず、実装が要求どおりかが分からないまま残ります。",
        "R3" => "その流れは、機能仕様の承認で確認し直されません。機能が関わっているなら、書き漏れです。",
        "R5" => "あとで仕様を変えたときに、この要求が影響を受けるかを、sdh impact でたどれません。",
        "V1" => "テストが通ったかを確認できません。",
        "V2" | "V5" => "どのコードでテストしたかが定まらず、合否を信用できません。",
        "V3" => "合格していない受入基準の振る舞いは、要求どおりかが分かりません。",
        "V4" => "直さない理由が誤っていると、仕様とコードの食い違いが残ります。",
        "V7" => "テストでコードのどこが実行され、どこが実行されていないかが分からないので、テストの足りない所を見つけられません。",
        "V8" => "コードを読めば分かる誤り（使っていない値・確認していないエラー・危うい書き方）が、誰も見ないまま残ります。",
        "V9" => "指摘された書き方が、そのまま本番のコードに残ります。",
        "V10" => "何を確認して合格としたかが残らないので、テストが受入基準どおりに確認しているかを、人が確認できません。",
        "C1" => "これまでの合否が変わります。見直す工程を確認しないと、古い前提が残ります。",
        "C2" => "影響が無いとは言えない部分が、確認しないまま残ります。",
        "C3" => "いま使っている利用者やほかのシステムが、動かなくなるおそれがあります。",
        "C4" => "なぜ変えるのかが分類されず、仕様を決める方法を見直すための情報が残りません。",
        _ => "",
    }
}

/// 要チェック項目に出す、P7 の種類の読み方（読む人に向けた言い方。01 の P7 の名前とは別に、何を決めるのかが分かるようにする）。
pub fn kind_label(kind: &str) -> &str {
    match kind {
        P7_RULER => "合否の判定基準を決める・変える",
        k => k,
    }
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
    /// 実装と検証（verify）だけ：検証の結果（テストの受領証と AI レビューの記録）
    pub verify: Option<VerifyInfo>,
}

/// 実装と検証の工程成果物で、本文の先頭に出す検証の結果。仕様ではなく、sdh attest・sdh review が残した記録から取る。
/// 承認する人が、テストが通ったことを画面で確かめられるようにするため（受領証は sdh が検査するが、人にも見せる）。
#[derive(Debug, Clone, Default)]
pub struct VerifyInfo {
    /// 受領証（今のコミットか、その後に記録だけを足したコミットのもの。sdh approve が使うものと同じ）
    pub receipt: Option<crate::attest::Receipt>,
    /// 今のコミットの受領証が無いときの、いちばん新しい受領証。実際の結果を見せるためだけに使う（確認の根拠にはしない）
    pub latest: Option<crate::attest::Receipt>,
    /// 受領証のコミット
    pub commit: String,
    /// 受領証が見つからないときの理由
    pub missing: String,
    /// 今のコミット
    pub head: String,
    /// AI レビューの記録
    pub review: Option<signoff::Review>,
    /// コミットしていない変更があるファイル（仕様と sdh の記録を除く。テストの後にコードが変わったかを見る）
    pub uncommitted: Vec<String>,
    /// 受領証のコミットより後のコミット（短い ID・題・変えたファイル）。記録だけを足したものかを、人が確かめられるように
    pub later: Vec<(String, String, Vec<String>)>,
}

/// 受入基準の結果の読み方。
pub fn result_label(r: &str) -> &'static str {
    match r {
        "pass" => "合格",
        "fail" => "不合格",
        "not_run" => "未実行",
        "skip" => "飛ばした",
        _ => "結果なし",
    }
}

/// AI レビューの指摘への対応の読み方。
pub fn resolution_label(r: &str) -> &str {
    match r {
        signoff::RESOLUTION_OPEN => "まだ対処していない",
        signoff::RESOLUTION_DECLINED => "意図どおりなので直さない",
        signoff::RESOLUTION_FALSE_POSITIVE => "指摘の誤り",
        x => x,
    }
}

fn load_verify(s: &Spec, bundle: &str) -> VerifyInfo {
    let root = s.root.as_path();
    let git = |args: &[&str]| crate::gitx::run(root, args);
    let mut vi = VerifyInfo { head: crate::gitx::head(root), ..Default::default() };
    match crate::attest::find_receipt(root, &git) {
        Ok((r, c)) => {
            vi.receipt = Some(r);
            if c != vi.head {
                let log = crate::gitx::run(root, &["-c", "core.quotepath=false", "log", "--relative", "--format=%x01%h%x02%s", "--name-only", &format!("{c}..HEAD")]).unwrap_or_default();
                for chunk in log.split('\u{1}').filter(|x| !x.trim().is_empty()) {
                    let mut lines = chunk.lines();
                    let head = lines.next().unwrap_or("");
                    let (id, subject) = head.split_once('\u{2}').unwrap_or((head, ""));
                    vi.later.push((id.to_string(), subject.to_string(), lines.filter(|l| !l.trim().is_empty()).map(str::to_string).collect()));
                }
            }
            vi.commit = c;
        }
        Err(e) => {
            vi.missing = e;
            vi.latest = crate::attest::latest_receipt(root);
        }
    }
    for r in vi.receipt.iter_mut().chain(vi.latest.iter_mut()).filter(|r| r.links.is_empty()) {
        r.links = old_links(s, r);
    }
    vi.review = signoff::load_review(root, bundle).ok().flatten();
    // sdh attest と同じ数え方（git に入れていない新しいファイルも数える）
    vi.uncommitted = crate::gitx::uncommitted(root).into_iter().filter(|p| !p.starts_with("spec/") && !p.starts_with(".sdh/") && !crate::attest::record_path(p)).collect();
    vi
}

/// 対応を残していない古い受領証の、受入基準とテストの対応。今のテストのコードから読む（コードを読むのは重いので、受領証ごとに 1 回）。
fn old_links(s: &Spec, r: &crate::attest::Receipt) -> BTreeMap<String, Vec<String>> {
    type Cache = std::collections::HashMap<(std::path::PathBuf, String), BTreeMap<String, Vec<String>>>;
    static CACHE: std::sync::Mutex<Option<Cache>> = std::sync::Mutex::new(None);
    let key = (s.root.clone(), format!("{} {}", r.commit, r.at));
    if let Some(x) = CACHE.lock().ok().and_then(|c| c.as_ref().and_then(|m| m.get(&key).cloned())) {
        return x;
    }
    let acs: Vec<String> = all_acceptance(s).into_iter().map(|(_, a)| a).collect();
    let facts = crate::check::observe(&s.root, env!("CARGO_PKG_VERSION")).map(|(f, _)| f).unwrap_or_default();
    let mut rc = r.clone();
    crate::attest::fill_links(&mut rc, &acs, &crate::attest::test_refs(&facts, &acs));
    if let Ok(mut c) = CACHE.lock() {
        c.get_or_insert_with(Default::default).insert(key, rc.links.clone());
    }
    rc.links
}

/// 仕様のすべての受入基準の ID（機能仕様の順）。
fn all_acceptance(s: &Spec) -> Vec<(String, String)> {
    s.features.iter().flat_map(|d| d.value.acceptance.iter().map(move |a| (d.value.id.clone(), a.id.clone()))).collect()
}

/// 工程成果物の表示を作る。
pub fn build(s: &Spec, bundle: &str) -> Result<View, String> {
    let (st, id) = signoff::parse(bundle)?;
    let mut files = vec![];
    for f in signoff::files(s, bundle)? {
        let text = std::fs::read_to_string(join(&s.root, &f)).map_err(|e| format!("{f} を読めません: {e}"))?;
        files.push((f, text));
    }
    let verify = if st.name == "verify" { Some(load_verify(s, bundle)) } else { None };
    let (questions, no_rules) = match st.name {
        "field" => (rules_field(s), false),
        "strategy" => (rules_strategy(s), false),
        "model" => (rules_model(s), false),
        "feature" => (rules_feature(s), false),
        "verify" => (rules_verify(s, verify.as_ref().expect("verify")), false),
        "change" => (rules_change(s, &id)?, false),
        _ => (vec![], true),
    };
    let mut questions = questions;
    cross_mark(&mut questions);
    Ok(View { bundle: bundle.to_string(), questions, no_rules, files, verify })
}

/// 同じ要素が、件数の少ない複数の決めることに出るとき、それぞれに「ほかの決めることにも出る」と書く
/// （例：受入基準の無い要求が、安全に関わる要求でもある。組み合わせて初めて重さが分かるため）。
/// まとめて決めた大きな一覧（30 件を超えるもの）は、ほとんどの要素を含むので数えない。
fn cross_mark(qs: &mut [Question]) {
    let id_re = regex::Regex::new(r"[A-Z][A-Z0-9]*-[0-9]+(?:-[0-9]+)*(?:-[A-Z][A-Z0-9]*)*").expect("正規表現");
    let ids: Vec<Vec<String>> = qs
        .iter()
        .map(|q| if q.items.len() > 30 { vec![] } else { q.items.iter().filter_map(|(k, _)| id_re.find(k).map(|m| m.as_str().to_string())).collect() })
        .collect();
    for i in 0..qs.len() {
        let mut lines: Vec<String> = vec![];
        for id in &ids[i] {
            let others: Vec<String> = (0..qs.len()).filter(|&j| j != i && ids[j].contains(id)).map(|j| format!("決めること {}", j + 1)).collect();
            if !others.is_empty() {
                lines.push(format!("{id}（{} にも出ています）", others.join("・")));
            }
        }
        if !lines.is_empty() {
            qs[i].evidence.push(("ほかの決定にも出る要素（合わせて判断する）".into(), lines.join("・")));
        }
    }
}

// ---------------------------------------------------------------- 共通の理由

/// 理由の書き出し（最初の「。」まで。「。」は含めない）。
fn lead_of(r: &str) -> &str {
    let r = r.trim();
    match r.find('。') {
        Some(i) => &r[..i],
        None => r,
    }
}

/// 多くの要素が同じ書き出しの理由を持つとき、その書き出し（3 件以上、かつ理由のある要素の半分以上）。
/// 例：「旧版とまったく同じ仕様にする（ADR-0001）」を、ほとんどの要求の理由に書いた案件。
/// 表では略して、それ以外の理由（その要素だけの理由）を目立たせる。
pub fn common_rationale<'a>(rs: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut n = 0;
    for r in rs.filter(|r| !r.trim().is_empty()) {
        n += 1;
        *counts.entry(lead_of(r)).or_default() += 1;
    }
    let (lead, c) = counts.into_iter().max_by_key(|(_, c)| *c)?;
    if c >= 3 && c * 2 >= n && !lead.is_empty() { Some(lead.to_string()) } else { None }
}

/// 工程成果物の中の、理由を持つ要素（要求・不変条件・方針・通しの約束・変換）の理由。
/// 理由を持つ要素（種類・ID・理由）。種類は「要求」「不変条件」「方針」「通しの約束」「変換」。
pub(crate) fn bundle_elements(s: &Spec, files: &[(String, String)]) -> Vec<(&'static str, String, String)> {
    let has = |p: &str| files.iter().any(|(f, _)| f == p);
    let mut out = vec![];
    for d in s.features.iter().filter(|d| has(&d.path)) {
        out.extend(d.value.requirements.iter().map(|r| ("要求", r.id.clone(), r.rationale.clone())));
    }
    for d in s.models.iter().filter(|d| has(&d.path)) {
        out.extend(d.value.aggregates.iter().flat_map(|a| a.invariants.iter().map(|i| ("不変条件", i.id.clone(), i.rationale.clone()))));
        out.extend(d.value.policies.iter().map(|p| ("方針", p.id.clone(), p.rationale.clone())));
    }
    for d in s.flows.iter().filter(|d| has(&d.path)) {
        out.extend(d.value.end_to_end.iter().map(|e| ("通しの約束", e.id.clone(), e.rationale.clone())));
    }
    if let Some(d) = s.context_map.as_ref().filter(|d| has(&d.path)) {
        out.extend(d.value.relations.iter().flat_map(|r| r.translations.iter().map(|t| ("変換", t.id.clone(), t.rationale.clone()))));
    }
    out
}

pub(crate) fn bundle_rationales(s: &Spec, files: &[(String, String)]) -> Vec<String> {
    bundle_elements(s, files).into_iter().map(|(_, _, r)| r).collect()
}

/// 理由の分け方。共通の理由だけ／共通の理由にその要素だけの補足を足したもの（補足を返す）／違う理由／理由が無い。
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    Common,
    CommonPlus(String),
    Other,
    Empty,
}

pub fn classify(r: &str, common: Option<&str>) -> Why {
    let r = r.trim();
    if r.is_empty() {
        return Why::Empty;
    }
    match common {
        Some(c) if lead_of(r) == c => {
            let rest = r[c.len()..].trim_start_matches(['。', ' ', '\n']).trim();
            if rest.is_empty() { Why::Common } else { Why::CommonPlus(rest.to_string()) }
        }
        _ => Why::Other,
    }
}

/// 共通の理由で決めた要素の内訳（種類ごとの数、補足のある数）を 1 文にする。
pub(crate) fn common_breakdown(els: &[(&'static str, String, String)], common: &str) -> (usize, String) {
    let mut by: Vec<(&str, usize)> = vec![];
    let mut plus = 0;
    for (k, _, r) in els {
        match classify(r, Some(common)) {
            Why::Common | Why::CommonPlus(_) => {
                if matches!(classify(r, Some(common)), Why::CommonPlus(_)) {
                    plus += 1;
                }
                match by.iter_mut().find(|(x, _)| x == k) {
                    Some(e) => e.1 += 1,
                    None => by.push((k, 1)),
                }
            }
            _ => {}
        }
    }
    let n: usize = by.iter().map(|(_, c)| c).sum();
    let kinds = by.iter().map(|(k, c)| format!("{k} {c} 件")).collect::<Vec<_>>().join("・");
    if by.len() == 1 {
        (n, format!("{kinds}（そのうち {plus} 件は、共通の理由に、その要素だけの補足を追加しています）"))
    } else {
        (n, format!("{kinds}（合わせて {n} 件。そのうち {plus} 件は、共通の理由に、その要素だけの補足を追加しています）"))
    }
}

/// 2 つの文の、違う所（共通の書き出しより後ろ）。
fn diff_tail<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    let p = a.char_indices().zip(b.chars()).take_while(|((_, x), y)| x == y).last().map(|((i, x), _)| i + x.len_utf8()).unwrap_or(0);
    (&a[p..], &b[p..])
}

/// コンテキストの、人が読む名前（見出しがあれば「隔離環境（environment）」の形。無ければ名前だけ）。
/// 英語の名前だけでは、何のコンテキストかを人がつかめないため。
pub(crate) fn ctx_label(s: &Spec, name: &str) -> String {
    let title = s.context_map.as_ref().and_then(|d| d.value.contexts.iter().find(|c| c.name == name)).map(|c| c.title.as_str()).unwrap_or("");
    if title.is_empty() { name.to_string() } else { format!("{title}（{name}）") }
}

/// 文が挙げる設計判断（ADR）の、ページへのリンク（見出しと場所）。
pub(crate) fn adr_links(text: &str) -> Vec<(String, String)> {
    let ids: BTreeSet<String> = regex::Regex::new(r"ADR-[0-9]+(?:-[A-Z][A-Z0-9]*)*").expect("正規表現").find_iter(text).map(|m| m.as_str().to_string()).collect();
    ids.into_iter().map(|id| (format!("{id}（設計判断の記録）を読む"), format!("/a/{id}"))).collect()
}

/// 設計判断（ADR）の ID → 「ID：題名（置き場所）」。
pub(crate) fn adr_titles(s: &Spec) -> BTreeMap<String, String> {
    s.decisions.iter().map(|d| (d.value.id.clone(), format!("{}：{}（{}）", d.value.id, d.value.title, d.path))).collect()
}

/// AI の目視の結果のファイル（.sdh/visual/。名前と、記録の数）。検査範囲の F4 で、人が開いて確かめる先として示す。
fn visual_files(root: &std::path::Path) -> Vec<(String, String)> {
    let dir = root.join(".sdh/visual");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .map(|it| {
            it.filter_map(|e| e.ok())
                .filter(|e| e.path().extension().is_some_and(|x| x == "ndjson"))
                .map(|e| {
                    let n = std::fs::read_to_string(e.path()).map(|t| t.lines().filter(|l| !l.trim().is_empty()).count()).unwrap_or(0);
                    ("目視の結果".to_string(), format!(".sdh/visual/{}（記録 {n} 件）", e.file_name().to_string_lossy()))
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    if out.is_empty() {
        out.push(("目視の結果".into(), "まだありません（.sdh/visual/ に無い）".into()));
    }
    out
}

/// 安全に関わる語（要求の文に含まれていれば、R7 で 1 件ずつ問う）。
/// 安全に関わる語の、人が読む名前（要判断事項の一覧で、種類ごとの件数を出すため）。
const SECURITY_LABELS: &[(&str, &str)] = &[
    ("dangerously", "権限の確認を飛ばす起動（--dangerously-skip-permissions）"),
    ("IS_SANDBOX", "root・管理者でも権限の確認を飛ばせるようにする（IS_SANDBOX）"),
    ("NOPASSWD", "パスワード無しの sudo"),
    ("--privileged", "特権コンテナ（--privileged）"),
    ("label=disable", "SELinux の隔離を無効にする（label=disable）"),
    ("docker.sock", "ホストのエンジンのソケットを渡す"),
    ("sudo", "sudo"),
    ("パスワード", "パスワード"),
    ("秘密", "秘密"),
    ("トークン", "トークン"),
    ("資格情報", "資格情報"),
];

/// 補足の理由が、共通の理由とは別の決定を含むか（「決めた」と書くか、共通の理由に無い設計判断の記録を挙げる）。
fn other_decision(extra: &str, common: &str, adr_re: &regex::Regex) -> bool {
    // 「決めておけるように」のような、決定を指さない「決め」は数えない
    let decided = regex::Regex::new(r"決め(た|ている|られた)|決定").expect("正規表現");
    decided.is_match(extra) || adr_re.find_iter(extra).any(|m| !common.contains(m.as_str()))
}

/// 文に分ける（「。」で。括弧の中の「。」では分けない）。
fn split_sentences(t: &str) -> Vec<String> {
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
    out.push(cur);
    out.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// 原文の YAML で、`- id: <id>` の行の直前に続くコメント（関係の理由を、コメントにだけ書いた仕様のため）。
fn comments_above(text: &str, id: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let Some(i) = lines.iter().position(|l| l.trim_start().trim_start_matches("- ").trim_start() == format!("id: {id}")) else { return String::new() };
    let mut out = vec![];
    for l in lines[..i].iter().rev() {
        let t = l.trim();
        if let Some(c) = t.strip_prefix('#') {
            out.push(c.trim().to_string());
        } else {
            break;
        }
    }
    out.reverse();
    out.join(" ")
}

/// 文の先頭 n 字（長ければ「…（続きは詳細）」）。
fn head_chars(t: &str, n: usize) -> String {
    if t.chars().count() <= n { t.to_string() } else { format!("{}…（続きは詳細）", t.chars().take(n).collect::<String>()) }
}

/// 理由と共通の理由の、足した部分と除いた部分（前後の同じ所を除いた残り）。
fn diff_parts(mine: &str, common: &str) -> (String, String) {
    let a: Vec<char> = mine.chars().collect();
    let b: Vec<char> = common.chars().collect();
    let p = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let q = a[p..].iter().rev().zip(b[p..].iter().rev()).take_while(|(x, y)| x == y).count();
    (a[p..a.len() - q].iter().collect(), b[p..b.len() - q].iter().collect())
}

/// 理由の違いを文で言う（共通の理由に語を足しただけ、などのとき）。言えなければ None。
fn diff_words(mine: &str, common: &str) -> Option<String> {
    let (ins, del) = diff_parts(mine, common);
    match (ins.is_empty(), del.is_empty()) {
        (false, true) => Some(format!("（共通の理由との違い：共通の理由に「{ins}」を追加している）")),
        (true, false) => Some(format!("（共通の理由との違い：共通の理由から「{del}」を除いている）")),
        (false, false) if ins.chars().count() + del.chars().count() <= 40 => Some(format!("（共通の理由との違い：共通の理由の「{del}」を「{ins}」に替えている）")),
        _ => None,
    }
}

/// 危うい順に並べる（前のものほど先に読む）。
const SECURITY_WORDS: &[&str] = &["dangerously", "IS_SANDBOX", "NOPASSWD", "--privileged", "label=disable", "docker.sock", "sudo", "パスワード", "秘密", "トークン", "資格情報"];

/// text の中で word を含む文（「。」か改行で区切る）を抜き出す。文が長すぎるときだけ、語の前後 n 字に縮める。
fn around(text: &str, word: &str, n: usize) -> String {
    let Some(byte) = text.find(word) else { return first_sentence(text) };
    let start = text[..byte].rfind(['。', '\n']).map(|i| i + text[i..].chars().next().map(char::len_utf8).unwrap_or(1)).unwrap_or(0);
    let end = text[byte..].find(['。', '\n']).map(|i| byte + i + text[byte + i..].chars().next().map(char::len_utf8).unwrap_or(1)).unwrap_or(text.len());
    let sentence = text[start..end].trim();
    if sentence.chars().count() <= n * 4 {
        return format!("{}{sentence}{}", if start > 0 { "…" } else { "" }, if end < text.len() { "…" } else { "" });
    }
    let t: Vec<char> = text.chars().collect();
    let at = text[..byte].chars().count();
    let from = at.saturating_sub(n);
    let to = (at + word.chars().count() + n).min(t.len());
    format!("{}{}{}", if from > 0 { "…" } else { "" }, t[from..to].iter().collect::<String>(), if to < t.len() { "…" } else { "" })
}

/// 最初の 1 文（「。」まで）。一覧で、途中で切らずに要点だけを見せるために使う。続きがあれば「（続きは詳細）」を添える。
pub fn first_sentence(t: &str) -> String {
    let t = t.trim();
    match t.find('。') {
        Some(i) if i + '。'.len_utf8() < t.len() => format!("{}（続きは詳細）", &t[..i + '。'.len_utf8()]),
        _ => t.to_string(),
    }
}

/// 文の書き出し（n 字まで。長ければ「…」を付ける）。
pub fn head_of(t: &str, n: usize) -> String {
    let t = t.trim();
    if t.chars().count() <= n { t.to_string() } else { t.chars().take(n).collect::<String>() + "…" }
}

/// 「ずれ」と「許容差」の説明（通しの約束の表の前に置く）。
pub const DRIFT_NOTE: &str = "<b>ずれ</b>とは、流れの始めのコンテキストが渡した値と、終わりのコンテキストが受け取った値の違いです。たとえば、始めに 1,000 円だった金額が、途中の端数処理のせいで終わりに 999 円になっていれば、ずれは 1 円です。<b>許容差</b>は、このずれをどこまで認めるかの上限です。0 は、始めと終わりの値が必ず一致しなければならないという意味です。";

/// 許容差の読み方。
pub fn tolerance_text(x: f64) -> String {
    if x == 0.0 { "0（ずれを許さない）".into() } else { num(x) }
}

// ---------------------------------------------------------------- 検査範囲の規則

fn rules_field(s: &Spec) -> Vec<Question> {
    let Some(d) = &s.field else { return vec![] };
    let f = &d.value;
    let code = f.code.clone().unwrap_or_default();
    let maps = &code.contexts;
    let mut qs = vec![];

    // F1：含める範囲の最上位のフォルダーに、コンテキストへの対応が 1 つも無い（未観測になる）
    for inc in &code.include {
        let root = top(inc);
        // 最上位を * で書いた範囲（**/*.go など）は、フォルダーでは比べられない。割り当てが 1 つでもあれば聞かない
        if (root.contains('*') && !maps.is_empty()) || maps.iter().any(|m| top(&m.r#match).contains('*')) {
            continue;
        }
        if !maps.iter().any(|m| top(&m.r#match) == root) {
            qs.push(Question {
                rule: "F1",
                kind: P7_UNOBSERVED,
                title: format!("検査の対象に含めたフォルダー `{inc}` は、どのコンテキストにも割り当てていないので、未観測になります。"),
                advice: "意図どおりなら、検査対象外（out_of_field）に理由を書く。sdh コマンドに検査させるなら、コンテキストへの割り当て（code.contexts）を追加する。".into(),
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
            advice: "検査するなら contexts に追加する。検査しないなら割り当てを削除する。".into(),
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
            // 置き場所の理由を補足（コメント）に書いた割り当ては、理由を根拠に添え、理由が正しいかだけを問う
            let text = std::fs::read_to_string(join(&s.root, &d.path)).unwrap_or_default();
            for (mi, m) in maps.iter().enumerate().filter(|(_, m)| shape(m) != main) {
                let ns = html::item_notes_in(&d.path, &text, &["code", "contexts"], mi);
                let mut evidence = vec![
                    ("この対応".into(), format!("{} → {} / {}", m.r#match, m.context, m.layer)),
                    ("ほかの形".into(), format!("{main}（{n} 件）")),
                ];
                let advice = if ns.is_empty() {
                    "意図した保存場所なら、このままでよい。".to_string()
                } else {
                    evidence.push(("書いてある理由".into(), ns.join(" ")));
                    "保存場所の理由が書いてある。理由が、この保存場所にする理由として正しいかを見る。".to_string()
                };
                qs.push(Question {
                    rule: "F3",
                    kind: P7_CHOICE,
                    title: format!("`{}` は、ほかの割り当て（`{main}`）と保存場所の形が違います。この下のコードは、{} の {} 層のコードとして検査されます。", m.r#match, ctx_label(s, &m.context), m.layer),
                    advice,
                    evidence,
                    place: "code.contexts".into(),
                    target: format!("field-map-{}", mi + 1),
                    ..Default::default()
                });
            }
        }
    }

    // F4：sdh コマンドが読めず、AI の目視に任せる言語（まとめて 1 問にする。同じ形の問いが続くと読み飛ばされるため）
    let visual: Vec<&crate::spec::Reader> = code.readers.iter().filter(|r| r.by == "visual").collect();
    if let Some(first) = visual.first() {
        qs.push(Question {
            rule: "F4",
            kind: P7_UNOBSERVED,
            title: format!("{} つの言語は、sdh コマンドが解析できないので、AI が読みます（目視）。", visual.len()),
            advice: "全部を照らす必要はない。目視の結果のページで、記録の多いファイルから 1 件、自分がよく知る元のファイルから 1 件を選び、記録を 2〜3 行、元のファイル（出典の行）と照らす。合っていれば、AI に読ませてよい。".into(),
            evidence: visual_files(&s.root),
            links: vec![("AI の目視の結果を見る".into(), "/v/".into())],
            items: visual.iter().map(|r| (r.lang.clone(), format!("対象のファイル（拡張子・名前）：{}", r.extensions.join("・")))).collect(),
            place: "code.readers".into(),
            target: format!("field-reader-{}", first.lang),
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

    // F6：検査対象外。sdh コマンドは確かめず、エラーも警告も出さないので、まとめて引き受けてもらう
    if !f.out_of_field.is_empty() {
        qs.push(Question {
            rule: "F6",
            kind: P7_UNOBSERVED,
            title: format!("次の {} 件は、sdh コマンドが検査しません。検査しないまま進めてよいですか。", f.out_of_field.len()),
            advice: "それぞれに、代わりにどこで確認するかが書かれているか、その確認方法で足りるかを見る（全文は詳細の表）。".into(),
            // 全文は本文の表にあるので、ここでは何を検査しないかの書き出しだけを並べる（同じ文を何度も読ませない）
            items: f
                .out_of_field
                .iter()
                .enumerate()
                .map(|(i, o)| {
                    if o.item.chars().count() > OUT_OF_FIELD_MAX {
                        (format!("{}（{} 字。長すぎるので、別の項目「検査対象外の {} 件目」で問う）", first_sentence(&o.item), o.item.chars().count(), i + 1), format!("代わりの確認方法：{}", first_sentence(&o.reason)))
                    } else {
                        (o.item.clone(), format!("代わりの確認方法：{}", o.reason))
                    }
                })
                .collect(),
            place: "out_of_field".into(),
            target: "field-out".into(),
            ..Default::default()
        });
    }

    // F7：検査対象外の項目が長い（検査しない理由のほかに、別の決まりを書き込んでいることが多い）
    for (i, o) in f.out_of_field.iter().enumerate() {
        let len = o.item.chars().count();
        if len > OUT_OF_FIELD_MAX {
            qs.push(Question {
                rule: "F7",
                kind: P7_UNOBSERVED,
                title: format!("検査対象外の {} 件目は {len} 字あります。検査しないものの説明のほかに、別のルールが入っていませんか。", i + 1),
                advice: "検査対象外には、何を・なぜ検査しないか・どこで確認するかだけを書く。ほかのルール（手順や条件）は、設計判断の記録（ADR）か機能仕様に移す。".into(),
                // 判断する本文そのものなので、畳まず、文ごとに改行して全文を出す
                evidence: vec![("本文（全文）".into(), split_sentences(&o.item).join("\n"))],
                place: "out_of_field".into(),
                target: format!("field-out-{}", i + 1),
                ..Default::default()
            });
        }
    }
    // F8：使っている外部の公開契約が書かれていない（無いなら [] と書く）
    if contracts::used(s).is_none() {
        qs.push(Question {
            rule: "F8",
            kind: P7_OUTSIDE,
            title: "このシステムが、外部のどの公開契約（API など）を使っているかが書かれていません。書かずに進めてよいですか。".into(),
            advice: "field.yaml の external_contracts に、使っている外部の API・サービス・OS の機能と、使う操作を書く。何も使っていなければ、空の一覧（[]）を書く。".into(),
            place: "field.yaml の external_contracts".into(),
            target: "field-uses".into(),
            ..Default::default()
        });
    }
    qs
}

/// 検査対象外の 1 件の長さの目安（字）。超えると F7 で問う。
pub const OUT_OF_FIELD_MAX: usize = 200;

/// パターンの最上位のフォルダー。
fn top(p: &str) -> &str {
    p.split('/').next().unwrap_or("")
}

// ---------------------------------------------------------------- 戦略設計の規則

/// このシステムの名前（context-map.yaml の name）。書かれていなければ None。
pub fn system_name(s: &Spec) -> Option<String> {
    s.context_map.as_ref().map(|m| m.value.name.trim().to_string()).filter(|n| !n.is_empty())
}

fn rules_strategy(s: &Spec) -> Vec<Question> {
    let mut qs = vec![];
    let (ctxs, rels) = match &s.context_map {
        Some(d) => (d.value.contexts.clone(), d.value.relations.clone()),
        None => (vec![], vec![]),
    };
    let mut qs_tail = vec![];
    // S8：このシステムの目的と、作る背景（何のために、なぜ作るか）。設計の全部の判断の拠りどころなので、先に問う
    if let Some(d) = &s.context_map {
        let (n, p, b) = (d.value.name.trim(), d.value.purpose.trim(), d.value.background.trim());
        if n.is_empty() || p.is_empty() || b.is_empty() {
            let gaps = [(n.is_empty(), "名前", "名前（name：図や解説でこのシステムを呼ぶ名前）"), (p.is_empty(), "目的", "目的（purpose：何のためのシステムか）"), (b.is_empty(), "作る背景", "背景（background：なぜ作るのか。困りごと・きっかけ・作らないと何が起きるか）")];
            let words: Vec<&str> = gaps.iter().filter(|g| g.0).map(|g| g.1).collect();
            let missing: Vec<&str> = gaps.iter().filter(|g| g.0).map(|g| g.2).collect();
            let what = match words.as_slice() {
                [a] => a.to_string(),
                [a, b] => format!("{a}と、{b}"),
                _ => format!("{}と、{}", words[..words.len() - 1].join("・"), words[words.len() - 1]),
            };
            qs_tail.push(Question {
                rule: "S8",
                kind: P7_OUTSIDE,
                title: format!("このシステムの{what}が、仕様に書かれていません。書かずに進めてよいですか。"),
                advice: "context-map.yaml に書く。name は図や解説で呼ぶ名前（フォルダーやリポジトリの名前ではなく、業務で呼ぶ名前）、purpose は 1 文、background は、なぜ作るのか（どんな困りごとか、何がきっかけか、作らないと何が起きるか）。AI が推測で埋めず、作ることを決めた人に聞く。".into(),
                evidence: vec![("書かれていない欄".into(), missing.join("\n"))],
                target: "cm-why".into(),
                place: "context-map.yaml の name・purpose・background".into(),
                ..Default::default()
            });
        }
    }
    // S9：外部に公開しているものが書かれていない（無いなら [] と書く）
    if s.context_map.is_some() && contracts::public(s).is_none() {
        qs_tail.push(Question {
            rule: "S9",
            kind: P7_OUTSIDE,
            title: "このシステムが、外部に何を公開しているか（公開契約）が書かれていません。書かずに進めてよいですか。".into(),
            advice: "context-map.yaml の public_contracts に、外の人やプログラムが使うもの（コマンド・API・設定ファイル・イベントなど）を書く。何も公開していなければ、空の一覧（[]）を書く。".into(),
            place: "context-map.yaml の public_contracts".into(),
            target: "sec-public".into(),
            ..Default::default()
        });
    }
    // S7：コンテキストと関係そのもの（規則で見つかるものが無くても、戦略設計の審査の中心なので、必ず問う）
    if !ctxs.is_empty() {
        let rel_lines: Vec<String> = rels
            .iter()
            .map(|r| {
                let why = if r.rationale.trim().is_empty() { String::new() } else { format!("（理由：{}）", first_sentence(&r.rationale)) };
                format!("{}：{} → {}{why}", r.id, ctx_label(s, &r.upstream), ctx_label(s, &r.downstream))
            })
            .collect();
        qs_tail.push(Question {
            rule: "S7",
            kind: P7_OUTSIDE,
            title: format!("業務を {} つのコンテキストに分け、コンテキストどうしの関係を {} 件にしています。このコンテキストの分け方と関係の向きは、業務の実態どおりですか。", ctxs.len(), rels.len()),
            advice: "コンテキストごとに、そこだけで使う用語と規則があるかを見る（同じ用語を別の意味で使う所が、コンテキストの境界になる）。関係の矢印は値を渡す向き。sdh コマンドは、コードがこの関係の向きにしか依存しないかを検査するが、コンテキストの分け方と向きそのものが正しいかは、人が決める。".into(),
            evidence: {
                let mut e = vec![
                    ("コンテキスト".to_string(), ctxs.iter().map(|c| ctx_label(s, &c.name)).collect::<Vec<_>>().join("・")),
                    ("関係（値を渡す向き）".into(), rel_lines.join("\n")),
                ];
                // 両方向の関係は、その 2 つの間の依存をどちらの向きにも認める（境界の検査がゆるむ）ので、理由を確かめる
                let mut both: BTreeSet<String> = BTreeSet::new();
                for a in &rels {
                    if a.upstream < a.downstream && rels.iter().any(|b| b.upstream == a.downstream && b.downstream == a.upstream) {
                        both.insert(format!("{} ⇄ {}", ctx_label(s, &a.upstream), ctx_label(s, &a.downstream)));
                    }
                }
                if !both.is_empty() {
                    // 理由の欄が無ければ、原文のコメント（その関係の直前）を抜き出して見せる
                    let raw = s.context_map.as_ref().and_then(|d| std::fs::read_to_string(s.root.join(&d.path)).ok()).unwrap_or_default();
                    let notes: Vec<String> = rels
                        .iter()
                        .filter(|a| rels.iter().any(|b| b.upstream == a.downstream && b.downstream == a.upstream))
                        .filter(|a| a.rationale.trim().is_empty())
                        .filter_map(|a| {
                            let c = comments_above(&raw, &a.id);
                            (!c.is_empty()).then(|| format!("{}：{}", a.id, head_chars(&c, 200)))
                        })
                        .collect();
                    if !notes.is_empty() {
                        e.push(("両方向の関係の、原文のコメント（関係の直前に書かれたもの）".into(), notes.join("\n")));
                    }
                    e.push((
                        if rels.iter().all(|r| r.rationale.trim().is_empty()) {
                            "両方向の関係（この組では、どちらの向きの参照も認めるので、この 2 つのあいだの参照は、境界の違反（CONTEXT-BOUNDARY）として報告されない。関係の理由（rationale）が書かれていないので、原文のコメントか書いた人に、そうする理由を確認する）".into()
                        } else {
                            "両方向の関係（この組では、どちらの向きの参照も認めるので、この 2 つのあいだの参照は、境界の違反（CONTEXT-BOUNDARY）として報告されない。上の関係の理由で、そうする訳を確認する）".into()
                        },
                        both.into_iter().collect::<Vec<_>>().join("・"),
                    ));
                }
                e
            },
            place: "spec/strategic/context-map.yaml".into(),
            target: "sheet-summary".into(),
            links: vec![("コンテキストと関係の原文（context-map.yaml。コメントに理由があれば、ここで読める）を読む".into(), "/r/strategy#file-spec/strategic/context-map.yaml".into())],
            ..Default::default()
        });
    }

    // S1：コンテキストが 2 つ以上あるのに、関係が無い。S2：どの関係にも出てこないコンテキスト
    if ctxs.len() >= 2 && rels.is_empty() {
        qs.push(Question {
            rule: "S1",
            kind: P7_CHOICE,
            title: format!("{} つのコンテキストの間に、関係が 1 つもありません。互いに独立でよいですか。", ctxs.len()),
            advice: "独立でないなら、関係（上流・下流・型・やり取りする値）を書く。関係が無いと、コンテキストをまたぐずれを sdh コマンドが検査できない。".into(),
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

    // S4：流れの通しの約束（基準）。共通の理由で決めた約束は、すべての流れをまとめて 1 問にし、
    // 個別の理由を持つ約束だけを、流れごとに問う（同じ形の問いが続くと読み飛ばされるため）
    let all: Vec<(&crate::spec::Doc<crate::spec::Flow>, &crate::spec::EndToEnd)> = s.flows.iter().flat_map(|d| d.value.end_to_end.iter().map(move |p| (d, p))).collect();
    let common = common_rationale(all.iter().map(|(_, p)| p.rationale.as_str()));
    let is_common = |p: &crate::spec::EndToEnd| common.as_deref().is_some_and(|c| lead_of(&p.rationale) == c);
    let bulk: Vec<&(&crate::spec::Doc<crate::spec::Flow>, &crate::spec::EndToEnd)> = all.iter().filter(|(_, p)| is_common(p)).collect();
    if let (Some(c), false) = (&common, bulk.is_empty()) {
        let tols: BTreeSet<String> = bulk.iter().map(|(_, p)| tolerance_text(p.tolerance)).collect();
        let flows: BTreeSet<&str> = bulk.iter().map(|(d, _)| d.value.id.as_str()).collect();
        // 約束ごとに、1 行の要旨と、その約束だけの補足の理由を並べる（ID だけでは判断できないため）
        let adr_re = regex::Regex::new(r"ADR-[0-9]+(?:-[A-Z][A-Z0-9]*)*").expect("正規表現");
        let mut items: Vec<(bool, String, String)> = bulk
            .iter()
            .map(|(d, p)| {
                let (other, extra) = match classify(&p.rationale, Some(c)) {
                    Why::CommonPlus(x) => (other_decision(&x, c, &adr_re), format!("補足の理由：{}", first_sentence(&x))),
                    _ => (false, String::new()),
                };
                let mark = if other { "【補足に別の決定】" } else { "" };
                (other, format!("{mark}{}（{}）{}：{}", p.id, d.value.id, if tols.len() == 1 { String::new() } else { format!("・許容差 {}", tolerance_text(p.tolerance)) }, first_sentence(&p.statement)), extra)
            })
            .collect();
        items.sort_by(|a, b| (!a.0, &a.1).cmp(&(!b.0, &b.1)));
        let others = items.iter().filter(|(o, _, _)| *o).count();
        let items: Vec<(String, String)> = items.into_iter().map(|(_, a, b)| (a, b)).collect();
        qs.push(Question {
            rule: "S4",
            kind: P7_RULER,
            title: format!("{} 本の流れの通しの約束 {} 件を、共通の理由でまとめて決めています。この理由で、まとめて決めてよいですか。", flows.len(), bulk.len()),
            advice: format!(
                "共通の理由が、これらの約束を決める理由として正しいかを確認する。{}約束ごとの全文は本文（詳細）にある。許容差は、流れの始めと終わりの値の違い（ずれ）を、どこまで認めるかの上限。0 は、必ず一致させることを表す。",
                if others > 0 { "一覧は、補足の理由に共通の理由とは別の決定を含むもの（【補足に別の決定】）を先に並べている。時間が無ければ、それだけを読む。" } else { "一覧は ID の順。補足の理由は、共通の理由を前提に追加した、その約束だけの説明。" }
            ),
            evidence: vec![
                ("共通の理由".into(), c.clone()),
                ("許容差".into(), tols.into_iter().collect::<Vec<_>>().join("・")),
                ("先に読むもの".into(), if others == 0 { "補足に、共通の理由とは別の決定を書いた約束はありません（理由の文に書かれていない決定は、sdh コマンドでは見つけられない）".into() } else { format!("補足に別の決定を含む約束 {others} 件（一覧の先頭）") }),
            ],
            items,
            place: "spec/flows/".into(),
            target: bulk.first().map(|(d, _)| format!("sec-e2e-{}", d.value.id)).unwrap_or_default(),
            links: adr_links(c),
        });
    }
    for d in &s.flows {
        let fl = &d.value;
        let own: Vec<&crate::spec::EndToEnd> = fl.end_to_end.iter().filter(|p| !is_common(p)).collect();
        if own.is_empty() {
            continue;
        }
        qs.push(Question {
            rule: "S4",
            kind: P7_RULER,
            title: format!("流れ {}（{}）の通しの約束 {} 件は、この内容でよいですか。", fl.id, fl.title, own.len()),
            advice: "約束ごとに、許容差と理由が業務の約束として正しいかを確認する。許容差は、流れの始めと終わりの値の違い（ずれ）を、どこまで認めるかの上限。0 は、必ず一致させることを表す。".into(),
            evidence: vec![("経路".into(), fl.steps.iter().map(|s| s.context.as_str()).collect::<Vec<_>>().join(" → "))],
            items: own.iter().map(|p| (format!("{}（許容差 {}）：{}", p.id, tolerance_text(p.tolerance), p.statement), format!("理由：{}", or_none(&p.rationale)))).collect(),
            place: d.path.clone(),
            target: format!("sec-e2e-{}", fl.id),
            links: vec![],
        });
    }

    // S5：1 つのコンテキストの中だけを通る流れ（流れは、コンテキストの間で値が受け渡される順序のはず）
    let single: Vec<(String, String)> = s
        .flows
        .iter()
        .filter(|d| d.value.steps.iter().map(|st| st.context.as_str()).collect::<BTreeSet<_>>().len() <= 1)
        .map(|d| (format!("{}：{}", d.value.id, d.value.title), format!("経由するコンテキスト：{}", d.value.steps.first().map(|st| ctx_label(s, &st.context)).unwrap_or_default())))
        .collect();
    if !single.is_empty() {
        qs.push(Question {
            rule: "S5",
            kind: P7_CHOICE,
            title: format!("{} 本の流れは、1 つのコンテキストの中で完結しています。流れとして書いてよいですか。", single.len()),
            advice: "流れは、コンテキストの間で値が受け渡される順序。またがないなら、通しの約束をそのコンテキストの不変条件や方針として書けないかを見る。値が実際にはほかのコンテキストも経由するなら、経路に追加してもらう。".into(),
            items: single,
            place: "spec/flows/".into(),
            target: "sheet-flows".into(),
            ..Default::default()
        });
    }

    // S6：同じ言葉が、コンテキストによって違う意味になる（まとめて 1 問にし、意味の全文は本文の表に任せる）
    if let Some(g) = &s.glossary {
        let multi: Vec<&crate::spec::Term> = g.value.terms.iter().filter(|t| t.meanings.len() >= 2).collect();
        if let Some(first) = multi.first() {
            qs.push(Question {
                rule: "S6",
                kind: P7_CHOICE,
                title: format!("{} 語は、コンテキストによって意味が違います。この区別でよいですか。", multi.len()),
                advice: "用語ごとに、コンテキストによる違いが業務の実態どおりかを見る（ここには意味の最初の 1 文だけを並べる。全文は詳細の「業務の用語」の表）。気になる用語だけ読めばよい。".into(),
                evidence: vec![("用語".into(), multi.iter().map(|t| format!("「{}」（{} つ）", t.term, t.meanings.len())).collect::<Vec<_>>().join("・"))],
                items: multi.iter().map(|t| (format!("「{}」", t.term), t.meanings.iter().map(|m| format!("{}：{}", ctx_label(s, &m.context), first_sentence(&m.definition))).collect::<Vec<_>>().join("\n"))).collect(),
                place: g.path.clone(),
                target: format!("term-{}", first.term),
                ..Default::default()
            });
        }
    }
    qs.extend(qs_tail);
    qs
}

// ---------------------------------------------------------------- 戦術設計・機能仕様・実装と検証の規則

/// 共通の理由と違う理由を持つ要素を問う（共通の理由で決めていないので、人が個別に決めたもの）。
/// 共通の理由で、まとめて決めた要素を問う（1 件ずつ読まずに済ませる代わりに、その理由そのものを人が引き受ける）。
fn common_reason_question(rule: &'static str, els: &[(&'static str, String, String)], texts: &BTreeMap<String, String>, adrs: &BTreeMap<String, String>, target: &str) -> Option<Question> {
    let common = common_rationale(els.iter().map(|(_, _, r)| r.as_str()))?;
    let (n, breakdown) = common_breakdown(els, &common);
    let mut evidence = vec![("共通の理由".to_string(), common.clone()), ("内訳".into(), breakdown)];
    let refs: Vec<String> = regex::Regex::new(r"ADR-[0-9]+(?:-[A-Z][A-Z0-9]*)*").expect("正規表現").find_iter(&common).filter_map(|m| adrs.get(m.as_str()).cloned()).collect();
    if !refs.is_empty() {
        evidence.push(("挙げている設計判断".into(), refs.join("／")));
    }
    let links = adr_links(&common);
    // まとめて決めた要素の一覧（気になる要素を探せるように。長いので畳んで出る）
    // 補足の中に、共通の理由とは別の決定（「決めた」や、別の設計判断の記録）があるものを先に並べ、印を付ける
    let adr_re = regex::Regex::new(r"ADR-[0-9]+(?:-[A-Z][A-Z0-9]*)*").expect("正規表現");
    let mut items: Vec<(bool, String, String)> = els
        .iter()
        .filter_map(|(k, id, r)| {
            let body = texts.get(id).map(|t| format!("　{}", first_sentence(t))).unwrap_or_default();
            match classify(r, Some(&common)) {
                Why::Common => Some((false, format!("{id}（{k}）{body}"), String::new())),
                Why::CommonPlus(x) => {
                    let other = other_decision(&x, &common, &adr_re);
                    let mark = if other { "【補足に別の決定】" } else { "" };
                    Some((other, format!("{mark}{id}（{k}）{body}"), format!("補足：{}", first_sentence(&x))))
                }
                _ => None,
            }
        })
        .collect();
    items.sort_by(|a, b| (!a.0, &a.1).cmp(&(!b.0, &b.1)));
    let others = items.iter().filter(|(o, _, _)| *o).count();
    if others > 0 {
        // 補足に別の決定を書いた要素は、共通の理由では説明できない別の判断なので、次の決めることで別に問う（ここの一覧からは除く）
        evidence.push(("別に問うもの".into(), format!("補足に、共通の理由とは別の決定を書いた要素 {others} 件は、この次の決めることで、1 件ずつ問います（この一覧には入れていません）")));
    }
    let items: Vec<(String, String)> = items.into_iter().filter(|(o, _, _)| !*o).map(|(_, a, b)| (a, b)).collect();
    Some(Question {
        rule,
        kind: P7_OUTSIDE,
        links,
        items,
        title: format!("{n} 件の要素を、共通の理由でまとめて決めています。この理由で、まとめて決めてよいですか。"),
        advice: "あなたが引き受けるのは「この理由で、まとめて決めてよい」ことだけ。共通の理由（と、それが挙げる設計判断の記録）が正しいかを見る。補足は、共通の理由を前提に追加した、その要素だけの説明で、まとめて引き受ける範囲に入る（気になるものだけ下の一覧で読む）。1 件ずつが理由どおり（たとえば旧バージョンどおり）かは、sdh コマンドは確認しない。確認したいなら、書いた人に確認方法（旧バージョンとの比較方法など）を聞く。".into(),
        evidence,
        place: "rationale".into(),
        target: target.into(),
        ..Default::default()
    })
}

/// 補足に、共通の理由とは別の決定を書いた要素（M5・R8）。共通の理由でまとめて決めた中に紛れさせず、本文と補足の全文で 1 件ずつ問う。
fn other_decision_question(rule: &'static str, els: &[(&'static str, String, String)], texts: &BTreeMap<String, String>) -> Option<Question> {
    let common = common_rationale(els.iter().map(|(_, _, r)| r.as_str()))?;
    let adr_re = regex::Regex::new(r"ADR-[0-9]+(?:-[A-Z][A-Z0-9]*)*").expect("正規表現");
    let items: Vec<(String, String)> = els
        .iter()
        .filter_map(|(k, id, r)| match classify(r, Some(&common)) {
            // 判断するのは補足（別の決定）なので、それを先頭に置き、本文は後ろに添える
            Why::CommonPlus(x) if other_decision(&x, &common, &adr_re) => {
                // 補足のうち、決定を書いた文（「決めた」「決定」を含む文、共通の理由に無い設計判断の記録を挙げる文）だけを見出しにする
                let decided = regex::Regex::new(r"決め(た|ている|られた)|決定").expect("正規表現");
                let picked: Vec<String> = split_sentences(&x).into_iter().filter(|t| decided.is_match(t) || adr_re.find_iter(t).any(|m| !common.contains(m.as_str()))).collect();
                let head = if picked.is_empty() { head_chars(&x, 100) } else { head_chars(&picked.join(""), 160) };
                Some((format!("{id}（{k}）　決定：{head}"), format!("本文：{}\n補足の全文：{x}", texts.get(id).map(|t| t.trim_start_matches("要求：").trim_start_matches("ルール：").to_string()).unwrap_or_default())))
            }
            _ => None,
        })
        .collect();
    if items.is_empty() {
        return None;
    }
    Some(Question {
        rule,
        kind: P7_OUTSIDE,
        title: format!("次の {} 件は、共通の理由に、その要素だけの別の決定を補足として追加しています。補足の決定でよいですか。", items.len()),
        advice: "補足は、共通の理由（たとえば旧バージョンどおり）とは別に、人がその要素だけについて決めたこと。共通の理由が正しくても、この決定は別に確認する。業務の事情として正しければよい。".into(),
        evidence: vec![("共通の理由".into(), common)],
        items,
        place: "rationale".into(),
        ..Default::default()
    })
}

fn uncommon_reasons(rule: &'static str, els: &[(&'static str, String, String)], texts: &BTreeMap<String, String>, adrs: &BTreeMap<String, String>, target: String, place: &str) -> Option<Question> {
    let common = common_rationale(els.iter().map(|(_, _, r)| r.as_str()))?;
    let odd: Vec<&(&str, String, String)> = els.iter().filter(|(_, _, r)| classify(r, Some(&common)) == Why::Other).collect();
    if odd.is_empty() {
        return None;
    }
    let same = els.iter().filter(|(_, _, r)| matches!(classify(r, Some(&common)), Why::Common | Why::CommonPlus(_))).count();
    let odd_links: Vec<(String, String)> = {
        let all: String = odd.iter().map(|(_, _, r)| r.as_str()).collect::<Vec<_>>().join(" ");
        adr_links(&all)
    };
    let mut kinds: Vec<&str> = vec![];
    for (k, _, _) in &odd {
        if !kinds.contains(k) {
            kinds.push(k);
        }
    }
    let what = kinds.join("・");
    let mut pool: Vec<&str> = vec![];
    for (k, _, _) in els {
        if !pool.contains(k) {
            pool.push(k);
        }
    }
    let pool = pool.join("・");
    // どれも共通の理由に同じ語を足しただけなら、題名でそう言う（補足との違いが分かるように）
    let adds: BTreeSet<Option<String>> = odd.iter().map(|(_, _, r)| diff_parts(lead_of(r), &common)).map(|(ins, del)| (!ins.is_empty() && del.is_empty()).then_some(ins)).collect();
    let title = match adds.iter().next() {
        Some(Some(ins)) if adds.len() == 1 => {
            let ins = ins.trim_start_matches(['・', '、', ' ']).to_string();
            format!("次の {} 件の{what}は、共通の理由（ほかの {same} 件の{pool}が使う理由）に {ins} を追加した、別の理由で決めています。追加した理由でよいですか。", odd.len())
        }
        _ => format!("次の {} 件の{what}は、共通の理由（ほかの {same} 件の{pool}が使う理由）と違う理由で決めています。この理由でよいですか。", odd.len()),
    };
    Some(Question {
        rule,
        kind: P7_OUTSIDE,
        title,
        advice: "共通の理由と違う所が、なぜ違うのかを、理由の文（と、理由が挙げる設計判断の記録）で確認する。業務の事情として正しければよい。補足との違い：共通の理由の文はそのままで、後ろに別の文を追加したものは「補足」として共通の理由の側に数える。ここに出すのは、共通の理由の文そのものを変えたもの（設計判断の記録を 1 つ追加しただけでも、別の判断を根拠にしているので、ここで問う）。".into(),
        evidence: vec![("比較する相手（共通の理由）".into(), common.clone())],
        items: odd
            .into_iter()
            .map(|(_, id, r)| {
                let (mine, theirs) = diff_tail(lead_of(r), &common);
                // 書き出しが途中まで同じときだけ、違う所を示す（まったく違う理由なら、理由の文で足りる）
                let shared = lead_of(r).len() - mine.len();
                let note = if mine.is_empty() || shared == 0 { String::new() } else { diff_words(lead_of(r), &common).unwrap_or_else(|| format!("（共通の理由との違い：「…{theirs}」が「…{mine}」）")) };
                // 理由が挙げる設計判断の記録（ADR）の題名を添える（判断の拠りどころを、ページの中で見られるように）
                let refs: Vec<String> = regex::Regex::new(r"ADR-[0-9]+(?:-[A-Z][A-Z0-9]*)*").expect("正規表現").find_iter(r).filter_map(|m| adrs.get(m.as_str()).cloned()).collect::<BTreeSet<_>>().into_iter().collect();
                let refs = if refs.is_empty() { String::new() } else { format!("\n挙げている設計判断：{}", refs.join("／")) };
                // 要判断事項の一覧で畳まずに読めるよう、本文と理由は最初の文だけにする（全文は詳細で読む）
                let body = texts.get(id).map(|t| format!("　{}", head_chars(t, 100))).unwrap_or_default();
                let note = if note.is_empty() { String::new() } else { format!("{note}\n") };
                (format!("{id}{body}"), format!("{note}理由：{}{refs}", first_sentence(r)))
            })
            .collect(),
        place: place.into(),
        target,
        links: odd_links,
    })
}

fn rules_model(s: &Spec) -> Vec<Question> {
    let mut qs = vec![];
    // 不変条件と方針（種類・id・理由）
    let mut els: Vec<(&'static str, String, String)> = vec![];
    for d in &s.models {
        for a in &d.value.aggregates {
            els.extend(a.invariants.iter().map(|i| ("不変条件", i.id.clone(), i.rationale.clone())));
        }
        els.extend(d.value.policies.iter().map(|p| ("方針", p.id.clone(), p.rationale.clone())));
    }
    let target_of = |id: &str| if id.starts_with("POL-") { format!("pol-{id}") } else { format!("inv-{id}") };
    // M1：理由の無い不変条件・方針
    let empty: Vec<(String, String)> = els.iter().filter(|(_, _, r)| r.trim().is_empty()).map(|(_, id, _)| (id.clone(), String::new())).collect();
    if let Some((first, _)) = empty.first() {
        qs.push(Question {
            rule: "M1",
            kind: P7_OUTSIDE,
            title: format!("理由の無い不変条件・方針が {} 件あります。理由が無いままでよいですか。", empty.len()),
            advice: "なぜそう決めたかを書く。理由が無いと、後で変えてよいかを判断できない。".into(),
            target: target_of(first),
            items: empty,
            place: "rationale".into(),
            ..Default::default()
        });
    }
    // M3：手本コード（真似てよいコード）が、前回の審査・承認から変わった（これから書くコードの手本が変わる）
    let st = signoff::evaluate(s, "model", crate::cli::VERSION);
    if st.changed.iter().any(|p| p == "spec/polestars.yaml")
        && let Some(d) = &s.polestars
    {
        qs.push(Question {
            rule: "M3",
            kind: P7_CHOICE,
            title: "手本コード（真似てよいコード）が、前回の承認から変わりました。この手本でよいですか。".into(),
            advice: "これから書くコードは手本コードの形と同じになる。手本にする型とコードが、意図したものかを確認する。".into(),
            items: d.value.polestars.iter().map(|p| (p.pattern.clone(), p.path.clone())).collect(),
            place: d.path.clone(),
            target: "sec-polestars".into(),
            ..Default::default()
        });
    }
    // M4：共通の理由でまとめて決めた要素
    let model_texts: BTreeMap<String, String> = s
        .models
        .iter()
        .flat_map(|d| d.value.aggregates.iter().flat_map(|a| a.invariants.iter().map(|i| (i.id.clone(), i.statement.clone()))).chain(d.value.policies.iter().map(|p| (p.id.clone(), p.statement.clone()))))
        .collect();
    if let Some(q) = common_reason_question("M4", &els, &model_texts, &adr_titles(s), "sheet-summary") {
        qs.push(q);
    }
    // M5：補足に別の決定を書いた不変条件・方針
    if let Some(mut q) = other_decision_question("M5", &els, &model_texts) {
        q.target = q.items.first().map(|(id, _)| target_of(id.split('（').next().unwrap_or(id))).unwrap_or_default();
        qs.push(q);
    }
    // M2：ほかの多くと違う理由
    let texts: BTreeMap<String, String> = s
        .models
        .iter()
        .flat_map(|d| d.value.aggregates.iter().flat_map(|a| a.invariants.iter().map(|i| (i.id.clone(), format!("ルール：{}", i.statement)))).chain(d.value.policies.iter().map(|p| (p.id.clone(), format!("方針：{}", p.statement)))))
        .collect();
    if let Some(q) = uncommon_reasons("M2", &els, &texts, &adr_titles(s), String::new(), "rationale") {
        let target = q.items.first().map(|(id, _)| target_of(id.split('　').next().unwrap_or(id))).unwrap_or(q.target.clone());
        qs.push(Question { target, ..q });
    }
    qs
}

fn rules_feature(s: &Spec) -> Vec<Question> {
    let mut qs = vec![];
    let reqs: Vec<(&crate::spec::Feature, &crate::spec::Requirement)> = s.features.iter().flat_map(|d| d.value.requirements.iter().map(move |r| (&d.value, r))).collect();
    // R9：目的（何のための機能か）の無い機能仕様。要求の理由（なぜそう振る舞うか）とは別に、機能そのものの存在理由を問う
    let no_purpose: Vec<(String, String)> = s.features.iter().filter(|d| d.value.purpose.trim().is_empty()).map(|d| (d.value.id.clone(), format!("機能：{}", d.value.title))).collect();
    let mut r9 = None;
    if let Some((first, _)) = no_purpose.first() {
        r9 = Some(Question {
            rule: "R9",
            kind: P7_OUTSIDE,
            title: format!("目的（何のための機能か）が書かれていない機能仕様が {} 件あります。書かずに進めてよいですか。", no_purpose.len()),
            advice: "機能仕様の YAML に purpose を書く。誰の、どんな困りごとを解くための機能か。要求の理由（rationale）は「なぜそう振る舞うか」で、機能の目的とは別のもの。AI が推測で埋めず、機能を求めた人に聞く。".into(),
            target: format!("why-{first}"),
            items: no_purpose,
            place: "機能仕様の purpose".into(),
            ..Default::default()
        });
    }
    // R1：理由の無い要求
    // 一覧には、要求の文の書き出しを添える（ID だけでは、何の要求か判断できないため）
    let ears = |r: &crate::spec::Requirement| format!("要求：{}", r.ears);
    let empty: Vec<(String, String)> = reqs.iter().filter(|(_, r)| r.rationale.trim().is_empty()).map(|(_, r)| (r.id.clone(), ears(r))).collect();
    if let Some((first, _)) = empty.first() {
        qs.push(Question {
            rule: "R1",
            kind: P7_OUTSIDE,
            title: format!("理由の無い要求が {} 件あります。理由が無いままでよいですか。", empty.len()),
            advice: "なぜそうするかを書く。理由が無いと、後で変えてよいかを判断できない。".into(),
            target: format!("req-{first}"),
            items: empty,
            place: "requirements の rationale".into(),
            ..Default::default()
        });
    }
    // R2：受入基準の無い要求（合格の条件が無いので、テストで確かめられない）
    let no_ac: Vec<(String, String)> = reqs
        .iter()
        .filter(|(f, r)| !f.acceptance.iter().any(|a| a.requirement == r.id))
        .map(|(f, r)| (format!("{}（{}）", r.id, f.id), format!("{}\n理由：{}", ears(r), or_none(&r.rationale))))
        .collect();
    if let Some(first) = reqs.iter().find(|(f, r)| !f.acceptance.iter().any(|a| a.requirement == r.id)).map(|(_, r)| r.id.clone()) {
        qs.push(Question {
            rule: "R2",
            kind: P7_UNOBSERVED,
            title: format!("受入基準の無い要求が {} 件あります。テストで確認しないままでよいですか。", no_ac.len()),
            advice: "要求が合格になる条件を、受入基準（前提・操作・結果）として書く。".into(),
            target: format!("req-{first}"),
            items: no_ac,
            place: "acceptance".into(),
            ..Default::default()
        });
    }
    // R3：どの機能仕様の要求も関わらない流れ（機能仕様の承認で、その流れを確かめ直さない）
    let touched: BTreeSet<&str> = reqs.iter().filter_map(|(_, r)| r.touches.as_ref()).flat_map(|t| t.flows.iter().map(String::as_str)).collect();
    let untouched: Vec<(String, String)> = s
        .flows
        .iter()
        .filter(|d| !touched.contains(d.value.id.as_str()))
        .map(|d| {
            let route = d.value.steps.iter().map(|st| ctx_label(s, &st.context)).collect::<Vec<_>>().join(" → ");
            // 経路のコンテキストに関わる要求を持つ機能（関わっていそうな機能。書き漏れかを判断する手がかり）
            let ctxs: BTreeSet<&str> = d.value.steps.iter().map(|st| st.context.as_str()).collect();
            let mut cands: Vec<(usize, String)> = s
                .features
                .iter()
                .filter_map(|fd| {
                    let n = fd.value.requirements.iter().filter(|r| r.touches.as_ref().is_some_and(|t| ctxs.contains(t.context.as_str()))).count();
                    (n > 0).then(|| (n, format!("{}（{}。そのコンテキストに関わる要求 {n} 件）", fd.value.id, fd.value.title)))
                })
                .collect();
            cands.sort_by(|a, b| b.0.cmp(&a.0));
            let more = cands.len().saturating_sub(3);
            let cand = if cands.is_empty() {
                "経路のコンテキストに関わる機能はありません".to_string()
            } else {
                format!(
                    "照らす候補の機能（コンテキストに関わる要求の多い順）：{}{}",
                    cands.iter().take(3).map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("、"),
                    if more > 0 { format!("。ほかに {more} 件") } else { String::new() }
                )
            };
            let e2e = d.value.end_to_end.iter().map(|p| format!("{}：{}", p.id, p.statement)).collect::<Vec<_>>().join("\n");
            // 照らす候補の機能を先に置く（項目の説明の 1 行目が、畳んだときの見出しになるため）
            (format!("{}：{}", d.value.id, d.value.title), format!("{cand}\n経路：{route}{}", if e2e.is_empty() { String::new() } else { format!("\n通しの約束：\n{e2e}") }))
        })
        .collect();
    if !untouched.is_empty() {
        qs.push(Question {
            rule: "R3",
            kind: P7_CHOICE,
            title: format!("どの要求も関わらない流れが {} 本あります。機能が関わらない流れでよいですか。", untouched.len()),
            advice: "候補の機能は、流れの経路のコンテキストに関わる要求の多い順に挙げている（そのコンテキストに関わる要求でも、この流れの値を作る・やり取りする・読むとは限らない）。挙げた機能が、その流れの値を作る・やり取りする・読むなら書き漏れなので、その機能の要求の「関わるもの」に流れを書いてもらう。どれもしないなら、このままでよい。".into(),
            items: untouched,
            place: "requirements の touches".into(),
            target: "feat-flows".into(),
            ..Default::default()
        });
    }
    // R5：何にも関わらない要求（どのコンテキストの、どの要素・流れの話かが分からず、影響範囲をたどれない）
    let loose: Vec<(String, String)> = reqs
        .iter()
        .filter(|(_, r)| r.touches.as_ref().is_none_or(|t| t.context.is_empty() && t.elements.is_empty() && t.flows.is_empty()))
        .map(|(_, r)| (r.id.clone(), ears(r)))
        .collect();
    if let Some((first, _)) = loose.first() {
        qs.push(Question {
            rule: "R5",
            kind: P7_UNOBSERVED,
            title: format!("関わるもの（コンテキスト・要素・流れ）を書いていない要求が {} 件あります。影響範囲をたどれないままでよいですか。", loose.len()),
            advice: "要求が関わるコンテキストと、要素（不変条件・方針など）か流れを、touches に書く。".into(),
            target: format!("req-{first}"),
            items: loose,
            place: "requirements の touches".into(),
            ..Default::default()
        });
    }
    // R7：安全に関わる語を含む要求（共通の理由でまとめて決めたものも含めて、1 件ずつ人が見る）
    // 危うい語（SECURITY_WORDS の前のほう）を含むものから並べ、語のまわりだけを抜き出す（全文は詳細で読む）
    let mut risky: Vec<(usize, String, String, String)> = reqs
        .iter()
        .filter_map(|(f, r)| {
            let hit: Vec<(usize, &str)> = SECURITY_WORDS.iter().copied().enumerate().filter(|(_, w)| r.ears.contains(w)).collect();
            let (rank, w0) = *hit.first()?;
            let words = hit.iter().map(|(_, w)| *w).collect::<Vec<_>>().join("・");
            // 抜き出しだけでは何の要求か分からないことがあるので、要求の書き出し（何をするときの決まりか）を先に添える
            let lead = first_sentence(&r.ears);
            let lead = if lead.chars().count() > 80 { format!("{}…", lead.chars().take(80).collect::<String>()) } else { lead };
            let hit = around(&r.ears, w0, 50);
            // 語が最初の文（最初の「。」まで）の中にあれば、抜き出しだけで何の要求かが分かる
            let first_end = r.ears.find('。').unwrap_or(r.ears.len());
            let why = if r.ears.find(w0).is_some_and(|b| b < first_end) { format!("該当の箇所：{hit}") } else { format!("該当の箇所：{hit}\n何の要求か：{lead}") };
            // 受入基準の数（0 なら、安全に関わるのにテストが無いことが、ここで分かるように）
            let acs = f.acceptance.iter().filter(|a| a.requirement == r.id).count();
            let ac = if acs == 0 { "受入基準なし".to_string() } else { format!("受入基準 {acs} 件") };
            Some((rank, r.id.clone(), format!("{}（{}・{ac}）【{words}】", r.id, f.id), why))
        })
        .collect();
    risky.sort_by_key(|(rank, id, _, _)| (*rank, id.clone()));
    let risky: Vec<(String, String, String)> = risky.into_iter().map(|(_, a, b, c)| (a, b, c)).collect();
    // 危うい設定（権限を広げる・隔離を外す）と、語を含むだけのもの（sudo・パスワードなど）を分ける。前者だけを一覧にする
    let high_rank = SECURITY_WORDS.iter().position(|w| *w == "sudo").unwrap_or(SECURITY_WORDS.len());
    let is_high = |id: &str| reqs.iter().any(|(_, r)| r.id == id && SECURITY_WORDS[..high_rank].iter().any(|w| r.ears.contains(w)));
    let (high, low): (Vec<_>, Vec<_>) = risky.iter().cloned().partition(|(id, _, _)| is_high(id));
    let risky = if high.is_empty() { low.clone() } else { high.clone() };
    let low_note = if high.is_empty() || low.is_empty() { None } else { Some(low.iter().map(|(id, _, _)| id.clone()).collect::<Vec<_>>().join("・")) };
    if let Some((first, _, _)) = risky.first() {
        let mut kinds: Vec<(&str, usize)> = vec![];
        // 種類ごとの件数は、一覧に出す危うい設定の種類だけを数える
        for (w, label) in SECURITY_LABELS.iter().filter(|(w, _)| low_note.is_none() || SECURITY_WORDS[..high_rank].contains(w)) {
            let n = reqs.iter().filter(|(_, r)| r.ears.contains(w)).count();
            if n > 0 {
                kinds.push((label, n));
            }
        }
        qs.push(Question {
            rule: "R7",
            evidence: {
                let mut e = vec![("種類ごとの件数（危うい順。1 件が複数に入ることがある）".to_string(), kinds.iter().map(|(l, n)| format!("{l} {n} 件")).collect::<Vec<_>>().join("・"))];
                if low_note.is_some() {
                    e.push(("語を含むだけの要求".into(), format!("ほかに {} 件（sudo・パスワードなどの語を含むが、権限を広げる設定ではないもの。一覧には出さない。気になれば詳細で読む）", low.len())));
                }
                e
            },
            kind: P7_OUTSIDE,
            title: if low_note.is_some() {
                format!("権限を広げる・隔離を無効にする設定を含む要求が {} 件あります（ほかに、sudo・パスワードなどの語を含む要求が {} 件）。この内容でよいですか。", high.len(), low.len())
            } else {
                format!("安全に関わる語（権限・パスワードなど）を含む要求が {} 件あります。この内容でよいですか。", risky.len())
            },
            advice: "共通の理由でまとめて決めた要求でも、権限を広げる・秘密を扱うものは、1 件ずつ見る。一覧は、危うい語（権限の確認を飛ばす・パスワード無しの sudo・特権など）を含むものから並べ、語のまわりだけを出している。上から読み、気になったものだけ、詳細で全文を読む。利用者の環境や秘密が、意図せず外に出たり、広い権限で動いたりしないかを確認する。".into(),
            target: format!("req-{first}"),
            items: risky.iter().map(|(_, a, b)| (a.clone(), b.clone())).collect(),
            place: "requirements".into(),
            ..Default::default()
        });
    }
    // R4：ほかの多くと違う理由
    let els: Vec<(&'static str, String, String)> = reqs.iter().map(|(_, r)| ("要求", r.id.clone(), r.rationale.clone())).collect();
    let req_texts: BTreeMap<String, String> = reqs.iter().map(|(_, r)| (r.id.clone(), r.ears.clone())).collect();
    if let Some(q) = common_reason_question("R6", &els, &req_texts, &adr_titles(s), "sheet-summary") {
        qs.push(q);
    }
    // R8：補足に別の決定を書いた要求
    if let Some(mut q) = other_decision_question("R8", &els, &req_texts) {
        q.target = q.items.first().map(|(id, _)| format!("req-{}", id.split('（').next().unwrap_or(id))).unwrap_or_default();
        qs.push(q);
    }
    let texts: BTreeMap<String, String> = reqs.iter().map(|(_, r)| (r.id.clone(), format!("要求：{}", r.ears))).collect();
    if let Some(q) = uncommon_reasons("R4", &els, &texts, &adr_titles(s), String::new(), "requirements の rationale") {
        let target = q.items.first().map(|(id, _)| format!("req-{}", id.split('　').next().unwrap_or(id))).unwrap_or_default();
        qs.push(Question { target, ..q });
    }
    qs.extend(r9);
    qs
}

fn rules_verify(s: &Spec, vi: &VerifyInfo) -> Vec<Question> {
    let mut qs = vec![];
    match &vi.receipt {
        None => qs.push(Question {
            rule: "V1",
            kind: P7_UNOBSERVED,
            title: "テストの受領証がありません。テストが通ったかを確認できません。".into(),
            advice: "sdh attest でテストを実行して受領証を作り、コミットする。".into(),
            evidence: vec![("理由".into(), vi.missing.clone())],
            place: ".sdh/attest".into(),
            target: "verify-receipt".into(),
            ..Default::default()
        }),
        Some(r) => {
            if r.dirty {
                qs.push(Question {
                    rule: "V2",
                    kind: P7_UNOBSERVED,
                    title: "受領証は、コミットしていない変更がある状態で作られています。どのコードでテストしたかが定まりません。".into(),
                    advice: "コミットしてから、sdh attest をやり直す。".into(),
                    evidence: vec![("受領証のコミット".into(), vi.commit.clone())],
                    place: ".sdh/attest".into(),
                    target: "verify-receipt".into(),
                    ..Default::default()
                });
            }
            let bad: Vec<(String, String)> = all_acceptance(s)
                .into_iter()
                .filter_map(|(_, ac)| {
                    let res = r.results.get(&ac).map(String::as_str).unwrap_or("");
                    (res != "pass").then(|| (ac, result_label(res).to_string()))
                })
                .collect();
            if !bad.is_empty() {
                qs.push(Question {
                    rule: "V3",
                    kind: P7_UNOBSERVED,
                    title: format!("合格していない受入基準が {} 件あります。", bad.len()),
                    advice: "不合格・未実行のものは、直してから sdh attest をやり直す。結果の無いものは、テストの名前に受入基準の番号が入っているかを確認する。".into(),
                    items: bad,
                    place: ".sdh/attest".into(),
                    target: "verify-notpass".into(),
                    ..Default::default()
                });
            }
        }
    }
    // V6：テストのコマンドが、テストを動かさずに、ほかで作った結果のファイルを読んでいる（cat など）
    if let Some(r) = &vi.receipt {
        let cmd = r.command.join(" ");
        let reads: Vec<String> = regex::Regex::new(r"(?:^|[\s;|&(])cat\s+([^\s;|&)]+)").expect("正規表現").captures_iter(&cmd).map(|c| c[1].to_string()).collect();
        if !reads.is_empty() {
            qs.push(Question {
                rule: "V6",
                kind: P7_UNOBSERVED,
                title: format!("テストのコマンドが、ほかで作ったテストの結果のファイルを {} 件読んでいます。その結果は、どこで作られたものか確認しましたか。", reads.len()),
                advice: "受領証には、どの受入基準の結果が読んだファイルから来たかの区別が無い（合否の数には、両方が混ざる）。読んだファイルが、どのコミットで、どこで（ローカル・CI など）テストを動かした結果かを、書いた人に聞く。CI で sdh recheck（受領証のテストの一部を動かし直して照らす）が通っているかは、PR の CI の結果で見る（このページには出ない）。".into(),
                items: reads.into_iter().map(|f| (f, String::new())).collect(),
                place: ".sdh/attest".into(),
                target: "verify-receipt".into(),
                ..Default::default()
            });
        }
    }
    // V10・V7・V8・V9：合格の根拠と、コードの品質の指標（カバレッジ・静的解析）
    if let Some(r) = &vi.receipt {
        let no_ev: Vec<(String, String)> = all_acceptance(s)
            .into_iter()
            .filter(|(_, ac)| r.results.get(ac).map(String::as_str) == Some("pass"))
            .filter(|(_, ac)| !r.has_evidence(ac))
            .map(|(_, ac)| (ac, "合格（実際の値の記録なし）".to_string()))
            .collect();
        if !no_ev.is_empty() {
            qs.push(Question {
                rule: "V10",
                kind: P7_UNOBSERVED,
                title: format!("合格した受入基準のうち {} 件は、テストが確認した実際の値を記録していません。何を確認して合格としたかを辿れません。", no_ev.len()),
                advice: "テストの中で、確認した実際の値を出力してから、sdh attest をやり直す（Go は t.Logf、Rust は println! と cargo test -- --show-output、JUnit の XML なら標準出力）。".into(),
                items: no_ev,
                place: ".sdh/attest".into(),
                target: "verify-receipt".into(),
                ..Default::default()
            });
        }
        if r.coverage.is_none() {
            qs.push(Question {
                rule: "V7",
                kind: P7_UNOBSERVED,
                title: "カバレッジを記録していません。テストでコードのどこが実行されたかが分かりません。".into(),
                advice: "sdh attest に --coverage でカバレッジのファイル（Go の coverprofile・LCOV・Cobertura・JaCoCo）を渡して、テストをやり直す。".into(),
                place: ".sdh/attest".into(),
                target: "verify-receipt".into(),
                ..Default::default()
            });
        }
        match &r.lint {
            None => qs.push(Question {
                rule: "V8",
                kind: P7_UNOBSERVED,
                title: "静的解析を記録していません。コードを読めば分かる誤りを、誰も確認していません。".into(),
                advice: "静的解析（go vet・golangci-lint・cargo clippy・ESLint など）の結果のファイルを、sdh attest に --lint で渡して、テストをやり直す。".into(),
                place: ".sdh/attest".into(),
                target: "verify-receipt".into(),
                ..Default::default()
            }),
            Some(l) => {
                let bad: Vec<&crate::attest::Finding> = l.findings.iter().filter(|f| matches!(f.level.as_str(), "error" | "warning")).collect();
                if !bad.is_empty() {
                    qs.push(Question {
                        rule: "V9",
                        kind: P7_CHOICE,
                        title: format!("静的解析の指摘が {} 件あります（error {}・warning {}）。直さないままでよいですか。", bad.len(), bad.iter().filter(|f| f.level == "error").count(), bad.iter().filter(|f| f.level == "warning").count()),
                        advice: "指摘ごとに、直すか、直さない理由（誤検出など）を書いた人に聞く。".into(),
                        items: bad.iter().take(30).map(|f| (format!("{}:{}　{}", f.file, f.line, f.rule), format!("{}（{}・{}）", f.message, f.level, f.tool))).collect(),
                        place: ".sdh/attest".into(),
                        target: "verify-receipt".into(),
                        ..Default::default()
                    });
                }
            }
        }
    }
    // V5：テストの後に、コードがコミットされずに変わっている（受領証の合否が、今のコードのものとは限らない）
    if !vi.uncommitted.is_empty() {
        qs.push(Question {
            rule: "V5",
            kind: P7_UNOBSERVED,
            title: format!("コミットしていない変更があるファイルが {} 件あります。受領証の合否は、今のコードのものとは限りません。", vi.uncommitted.len()),
            advice: "変更をコミットしてから sdh attest をやり直すか、変更を元に戻す。".into(),
            items: vi.uncommitted.iter().map(|p| (p.clone(), String::new())).collect(),
            place: "git status".into(),
            target: "verify-receipt".into(),
            ..Default::default()
        });
    }
    // V4：AI レビューで直さずに残した指摘
    if let Some(rv) = &vi.review {
        let left: Vec<(String, String)> = rv
            .reviews
            .iter()
            .flat_map(|x| x.findings.iter().map(move |f| (format!("{}：{}", x.reviewer, f.summary), format!("{}{}", resolution_label(&f.resolution), if f.reason.is_empty() { String::new() } else { format!("（{}）", f.reason) }))))
            .map(|(item, why)| {
                // 指摘の文にある英字の語（パスや名前）を含む要求を、関わる要求として添える（機能仕様の文との食い違いを、ページをまたいで見つけられるように）
                let tokens: Vec<String> = regex::Regex::new(r"[A-Za-z0-9_.]+[-/][A-Za-z0-9_./-]+").expect("正規表現").find_iter(&item).map(|m| m.as_str().to_string()).filter(|t| t.len() >= 6).collect();
                let rel: Vec<String> = s
                    .features
                    .iter()
                    .flat_map(|d| d.value.requirements.iter().map(move |r| (d, r)))
                    .filter(|(_, r)| tokens.iter().any(|t| r.ears.contains(t.as_str())))
                    .map(|(d, r)| format!("{}（{}）", r.id, d.value.id))
                    .collect();
                let rel = if rel.is_empty() { String::new() } else { format!("\n指摘の語を含む要求：{}", rel.join("、")) };
                (item, format!("{why}{rel}"))
            })
            .collect();
        if !left.is_empty() {
            qs.push(Question {
                rule: "V4",
                kind: P7_CHOICE,
                title: format!("AI レビューの指摘のうち、直さずに残したものが {} 件あります。直さないままでよいですか。", left.len()),
                advice: "直さない理由が、利用者に見える振る舞いや仕様との食い違いを残さないかを確認する。".into(),
                items: left,
                place: crate::signoff::review_path(&rv.bundle),
                target: "verify-review".into(),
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

/// 要素が基準（通しの約束・法則・コンテキスト）なら、その種類を返す。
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

    // C1：影響する要素に、基準（通しの約束・法則・コンテキスト）がある
    let rulers: Vec<(String, String)> = c.affects.iter().filter_map(|a| ruler_kind(s, a).map(|k| (a.clone(), k.to_string()))).collect();
    if !rulers.is_empty() {
        qs.push(Question {
            rule: "C1",
            kind: P7_RULER,
            title: format!("この変更は、判定の基準（通しの約束・法則・コンテキスト）を {} 件変えます。", rulers.len()),
            advice: "基準を変えると、これまでの合否が変わる。変える理由が出典にあるかを確認し、`sdh impact` が出す見直し始める工程から確認し直す。".into(),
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

/// 要チェック項目の見出しの行（ハッシュ値に使う。形を変えると、台本のハッシュ値がすべて変わる）。
fn text(v: &View) -> String {
    // ハッシュ値には、審査・承認の状態や手元の状態で変わるもの（M3：前回の承認から手本コードが変わった、V5：コミットしていない変更、
    // F4 の根拠：目視の記録の数）を入れない。承認した直後や、作業ツリーの違いで、台本が古くならないように
    let mut stable = v.clone();
    stable.questions.retain(|q| !matches!(q.rule, "M3" | "V5"));
    for q in stable.questions.iter_mut().filter(|q| q.rule == "F4") {
        q.evidence.clear();
    }
    let mut o = format!("{} の審査・承認で決めること：{} 件\n", stable.bundle, stable.questions.len());
    if stable.no_rules {
        o.push_str(&format!("（{} の要チェック項目を見つける規則は、まだありません）\n", stable.bundle));
    }
    o.push_str(&checks_text(&stable));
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

/// 表示のハッシュ値（問いと、工程成果物のファイルの中身から作る）。
pub fn fingerprint(v: &View) -> String {
    let mut b = text(v);
    for (p, t) in &v.files {
        b.push_str(p);
        b.push('\n');
        b.push_str(t);
    }
    // 検証の結果も本文に出すので、受領証とレビューが変われば台本も古くなる（合否を語る台本が、古い結果のまま残らないように）
    if let Some(vi) = &v.verify {
        b.push_str(&format!("\nreceipt {}\n", vi.commit));
        if let Some(r) = &vi.latest {
            b.push_str(&format!("latest {} {}\n", r.commit, r.at));
        }
        if let Some(r) = &vi.receipt {
            b.push_str(&format!("{} {}\n", r.dirty, r.at));
            for (k, x) in &r.results {
                b.push_str(&format!("{k}={x}\n"));
            }
            // 合格の根拠と品質の指標（記録したときだけ。古い受領証のハッシュ値は変えない）
            if !r.evidence.is_empty() {
                b.push_str(&format!("evidence {}\n", r.evidence.len()));
            }
            if let Some(c) = &r.coverage {
                let (x, y) = c.total();
                b.push_str(&format!("coverage {x}/{y}\n"));
            }
            if let Some(l) = &r.lint {
                b.push_str(&format!("lint {} {}\n", l.tools.join(","), l.findings.len()));
            }
        }
        if let Some(rv) = &vi.review {
            b.push_str(&format!("review {} {}\n", rv.round, rv.at));
        }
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
    /// 台本があり、形もハッシュ値も合っている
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
    let page = match render_with_base(s, &v, &base, None) {
        Ok(r) => r,
        Err(e) => return ScriptState::Problems(vec![e]),
    };
    let ids: BTreeSet<String> = page.targets.iter().map(|(id, _)| id.clone()).collect();
    match parse_explain(&text, &v.bundle, &fingerprint(&v), &ids) {
        Ok(e) => {
            // 字幕の数は、指す場所の本文にあること
            let nums = explain::number_problems(&e, &diff::element_texts(&page.html, &ids));
            if !nums.is_empty() {
                return ScriptState::Problems(nums);
            }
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

/// 解説の台本を書く（書き直す）必要のある工程成果物と、その理由。台本は、審査・承認の前に毎回書く（AI の合議に任せているときも、書き出しの前も）。
/// - 無い：確認したことのある工程と、次に確認する工程。まだ始めていない工程は数えない
/// - 古い・問題がある：どの工程でも
/// - 承認済みの変更要求の台本は、その時点の記録なので、書き直しも書き足しもしない
pub fn script_gaps(s: &Spec) -> Vec<(String, &'static str)> {
    let mut out = vec![];
    let mut reached = false; // 次に確認する工程まで見たか
    for b in crate::signoff::all_bundles(s) {
        let st = crate::signoff::evaluate(s, &b, crate::cli::VERSION).status;
        let (change, valid) = (b.starts_with("change:"), st == crate::signoff::VALID);
        if change && valid {
            continue;
        }
        let due = change || valid || st == crate::signoff::STALE || !reached;
        if !change && !valid {
            reached = true;
        }
        match script_state(s, &b) {
            ScriptState::Ok(_) => {}
            ScriptState::None if due && build(s, &b).is_ok_and(|v| !v.files.is_empty()) => out.push((b, "まだ無い")),
            ScriptState::None => {}
            ScriptState::Problems(ps) => {
                let why = if ps.iter().any(|p| p.starts_with("台本が古い")) { "古い（本文が変わった）" } else { "問題がある" };
                out.push((b, why));
            }
        }
    }
    out
}

/// git に入っている音声（音声は台本から作り直せるので、git に入れない）。
pub fn tracked_audio(root: &std::path::Path) -> Vec<String> {
    let audio = format!("{EXPLAIN_DIR}/audio");
    let out = crate::gitx::run(root, &["ls-files", "-z", "--", &audio, "demo/audio"]).unwrap_or_default();
    out.split('\0').filter(|p| p.ends_with(".wav") || p.ends_with(".mp3")).map(str::to_string).collect()
}

/// git に入っていない解説の台本（コミットしていないもの・.gitignore で外れているもの）と、その理由。
pub fn untracked_scripts(root: &std::path::Path) -> Vec<(String, &'static str)> {
    let dir = format!("{EXPLAIN_DIR}/");
    let script = |p: &str| p.strip_prefix(&dir).is_some_and(|x| !x.contains('/') && x.ends_with(".yaml"));
    let mut out: Vec<(String, &'static str)> = crate::gitx::uncommitted(root).into_iter().filter(|p| script(p)).map(|p| (p, "コミットしていない")).collect();
    let ignored = crate::gitx::run(root, &["ls-files", "-o", "-i", "--exclude-standard", "-z", "--", EXPLAIN_DIR]).unwrap_or_default();
    out.extend(ignored.split('\0').filter(|p| script(p)).map(|p| (p.to_string(), ".gitignore で git から外れている（外している行を直す）")));
    out.sort();
    out.dedup();
    out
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
    let vb = View { bundle: v.bundle.clone(), questions: vec![], no_rules: v.no_rules, files, verify: v.verify.clone() };
    Ok((sb, vb, dir))
}

/// 失効した工程成果物の、前回の審査・承認の記録の中身（記録にあるブロブ）から作った基点の本文と、その説明。
/// 全体解説を読み直す人が、前回の審査・承認から変わった所を探さずに済むようにする（変更要求の base と同じ印を付ける）。
/// 記録の後に変わったファイルが無いとき（前の工程の失効だけのとき）や、ブロブを git から取り出せないときは None。
fn record_base(s: &Spec, v: &View) -> Option<(Spec, View, crate::check::TempDir, String)> {
    let st = signoff::evaluate(s, &v.bundle, crate::cli::VERSION);
    if st.status != signoff::STALE || st.changed.is_empty() {
        return None;
    }
    let rec = st.record?;
    let dir = crate::check::TempDir::new("sdh-record").ok()?;
    copy_tree(&join(&s.root, "spec"), &dir.path().join("spec")).ok()?;
    // 記録のパスは、spec/ の下の相対パスだけを使う（絶対パスや .. で、一時フォルダーの外に書かないように）
    let safe = |p: &str| p.starts_with("spec/") && !p.contains('#') && !p.contains('\\') && std::path::Path::new(p).components().all(|c| matches!(c, std::path::Component::Normal(_)));
    for f in rec.files.iter().filter(|f| safe(&f.path)) {
        let text = crate::gitx::show(&s.root, &f.blob)?;
        let p = dir.path().join(&f.path);
        std::fs::create_dir_all(p.parent()?).ok()?;
        std::fs::write(&p, text + "\n").ok()?;
    }
    // 記録の後に足したファイルは、基点には無い
    for (p, _) in &v.files {
        if !rec.files.iter().any(|f| &f.path == p) {
            let _ = std::fs::remove_file(dir.path().join(p));
        }
    }
    let (sb, _) = crate::spec::load(dir.path()).ok()?;
    let mut files = vec![];
    for (p, _) in &v.files {
        if let Ok(t) = std::fs::read_to_string(dir.path().join(p)) {
            files.push((p.clone(), t));
        }
    }
    let vb = View { bundle: v.bundle.clone(), questions: vec![], no_rules: v.no_rules, files, verify: v.verify.clone() };
    let label = format!("前回の{}（{}）の記録", signoff::kind_text(&rec.kind), rec.at);
    Some((sb, vb, dir, label))
}

/// フォルダーを丸ごと写す。
fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let p = e.path();
        if e.file_type()?.is_dir() {
            copy_tree(&p, &to.join(e.file_name()))?;
        } else {
            std::fs::copy(&p, to.join(e.file_name()))?;
        }
    }
    Ok(())
}

/// 見比べる基点の本文。base_ref があればそのコミット、無ければ前回の審査・承認の記録（失効しているときだけ）。
fn base_for(s: &Spec, v: &View, base_ref: &str) -> Result<Option<(Spec, View, crate::check::TempDir, String)>, String> {
    if base_ref.is_empty() {
        return Ok(record_base(s, v));
    }
    let (sb, vb, dir) = base_view(s, v, base_ref)?;
    Ok(Some((sb, vb, dir, base_ref.to_string())))
}

/// 要判断事項と要約のページ。見比べる基点があれば、「前回から変わったもの」の節を足す（変わった要素の一覧と、詳細のページへのリンク）。
pub fn render_with_base(s: &Spec, v: &View, base_ref: &str, ex: Option<&Explain>) -> Result<Rendered, String> {
    let mut now = render(s, v, ex);
    let Some((sb, vb, _dir, label)) = base_for(s, v, base_ref)? else {
        // 比べる前回が無くても、節は置く（台本が「前回から変わったもの」を指していても、承認した後に壊れないように）
        let st = signoff::evaluate(s, &v.bundle, crate::cli::VERSION);
        let why = match st.status.as_str() {
            signoff::VALID => "今の内容は、前回の審査・承認のときから変わっていません。".to_string(),
            signoff::STALE if st.changed.is_empty() => {
                format!("この工程の内容は、前回の審査・承認のときから変わっていません。{}ため、確認し直しになっています。", html::escape(&st.reason).trim_end_matches('。').replace("有効でない", "有効でなくなった"))
            }
            signoff::STALE => format!("前回の記録の中身を git から取り出せないので、比較できません。前回から変わったファイル：{}", st.changed.iter().map(|f| html::escape(f)).collect::<Vec<_>>().join("、")),
            _ => "比較する前回の記録がありません（まだ一度も審査・承認していないため）。初めての審査・承認なので、上の「決めること」だけを見ればよい。".to_string(),
        };
        let section = format!("<h2 id=\"diff\">前回から変わったもの</h2><p class=\"lead2\">{why}</p>");
        now.html = now.html.replace(html::CHANGES_MARK, &section);
        let at = now.targets.iter().position(|(id, _)| id.starts_with("verify-") || id == "sheet-details").unwrap_or(now.targets.len());
        now.targets.insert(at, ("diff".into(), "前回から変わったもの".into()));
        return Ok(now);
    };
    // 変更要求は、要判断事項の一覧に本文を載せているので、要判断事項の一覧の上で見比べる（台本が old-…・del-… を指せるように）
    if v.bundle.starts_with("change:") {
        let base = render(&sb, &vb, None);
        now.html = now.html.replace(html::CHANGES_MARK, "");
        let b = base.html.replace(html::CHANGES_MARK, "");
        let d = diff::mark(&now.html, &b, &now.targets, &base.targets, &label);
        let mut targets = now.targets;
        targets.extend(diff::extra_targets(&d));
        let changes = Some((d.added.len(), d.changed.len(), d.removed.len()));
        return Ok(Rendered { html: d.html, targets, changes, chars: now.chars });
    }
    let a = render_detail(s, v, "*");
    let b = render_detail(&sb, &vb, "*");
    let d = diff::mark(&a.html, &b.html, &a.targets, &b.targets, &label);
    let link = |xs: &[(String, String)]| -> String {
        if xs.is_empty() {
            return "<li class=\"dim\">なし</li>".into();
        }
        xs.iter().map(|(id, l)| format!("<li><a href=\"{}\">{}</a></li>", detail_href(&v.bundle, &part_of(s, v, id), id), html_escape(l))).collect()
    };
    let gone: String = if d.removed.is_empty() { "<li class=\"dim\">なし</li>".into() } else { d.removed.iter().map(|(_, l)| format!("<li>{}</li>", html_escape(l))).collect() };
    let base_text = if !label.contains(char::is_whitespace) && label.is_ascii() { format!("基点 <code>{}</code> ", html_escape(&label)) } else { html_escape(&label) };
    let section = format!(
        "<h2 id=\"diff\">前回から変わったもの（追加した {}・変えた {}・削除した {}）</h2><p class=\"lead2\">{base_text}からの違いです。変わっていない要素は、読み直す必要はありません。詳細のページでは、追加した要素を緑、変えた要素を黄のマークで示し、変える前の内容を取り消し線で並べています。</p>\
<div class=\"dcols\"><div><b>追加した</b><ul>{}</ul></div><div><b>変えた</b><ul>{}</ul></div><div><b>削除した</b><ul>{gone}</ul></div></div>",
        d.added.len(),
        d.changed.len(),
        d.removed.len(),
        link(&d.added),
        link(&d.changed),
    );
    now.html = now.html.replace(html::CHANGES_MARK, &section);
    now.chars += text_len(&section);
    let at = now.targets.iter().position(|(id, _)| id.starts_with("verify-") || id == "sheet-details").unwrap_or(now.targets.len());
    now.targets.insert(at, ("diff".into(), "前回から変わったもの".into()));
    now.changes = Some((d.added.len(), d.changed.len(), d.removed.len()));
    Ok(now)
}

/// 詳細のページ。見比べる基点があれば、変わった要素に印を付ける。
pub fn render_detail_with_base(s: &Spec, v: &View, part: &str, base_ref: &str) -> Result<Rendered, String> {
    let now = render_detail(s, v, part);
    let Some((sb, vb, _dir, label)) = base_for(s, v, base_ref)? else { return Ok(now) };
    let b = render_detail(&sb, &vb, part);
    let d = diff::mark(&now.html, &b.html, &now.targets, &b.targets, &label);
    let changes = Some((d.added.len(), d.changed.len(), d.removed.len()));
    let mut targets = now.targets;
    targets.extend(diff::extra_targets(&d));
    Ok(Rendered { html: d.html, targets, changes, chars: 0 })
}

/// 台本が指せる場所（見比べる基点があれば、変わる前と後の印も含む）。
pub fn targets_with_base(s: &Spec, v: &View, base_ref: &str) -> Result<Vec<(String, String)>, String> {
    Ok(render_with_base(s, v, base_ref, None)?.targets)
}

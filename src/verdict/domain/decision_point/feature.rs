//! 機能仕様の要判断事項：理由・受入基準・関わるもの・安全に関わる語（R1〜R11）。

use std::collections::BTreeSet;

use super::DecisionKind::{Choice, Outside, Unobserved};
use super::reason_rules::{Element, ReasonedElements};
use super::security_words::{SECURITY_WORDS, SecurityWord, sentence_with};
use super::wording::{context_label, first_sentence, or_none};
use super::{DecisionItem, DecisionPoint};
use crate::specification::domain::feature::{Feature, Requirement, Touches};
use crate::specification::domain::flow::Flow;
use crate::specification::domain::spec::Spec;

const TOUCHES: &str = "requirements の touches";
/// 流れに関わりそうな機能を、いくつまで挙げるか。
const MOST_CANDIDATES: usize = 3;
/// 要求の書き出しの長さ（字）。
const LEAD_LENGTH: usize = 80;

type Requirements<'a> = [(&'a Feature, &'a Requirement)];

pub fn feature_points(spec: &Spec) -> Vec<DecisionPoint> {
    let requirements: Vec<(&Feature, &Requirement)> = spec.features.iter().flat_map(|f| f.value.requirements.iter().map(|r| (&f.value, r))).collect();
    let elements = requirements.iter().map(|(_, r)| Element { kind: "要求", id: &r.id, rationale: &r.rationale, text: &r.ears });
    let elements = ReasonedElements::new(spec, elements.collect());
    let points = [
        without_reason(&requirements),
        without_acceptance(&requirements),
        untouched_flows(spec, &requirements),
        undepended_contracts(spec, &requirements),
        undepended_environments(spec, &requirements),
        touching_nothing(&requirements),
        security_related(&requirements),
        elements.commonly_decided("R6"),
        elements.otherwise_decided("R8", place_of),
        elements.differently_decided("R4", "requirements の rationale", place_of, |_| "要求"),
        without_purpose(spec),
    ];
    points.into_iter().flatten().collect()
}

fn place_of(id: &str) -> String {
    format!("req-{id}")
}

/// 要求の文を付けた項目。ID だけでは、何の要求かを判断できない。
fn requirement_item(requirement: &Requirement) -> DecisionItem {
    DecisionItem::new(&requirement.id, format!("要求：{}", requirement.ears))
}

fn touches<'a>(requirements: &'a Requirements) -> impl Iterator<Item = &'a Touches> {
    requirements.iter().filter_map(|(_, r)| r.touches.as_ref())
}

/// R1：理由の無い要求。
fn without_reason(requirements: &Requirements) -> Option<DecisionPoint> {
    let missing: Vec<_> = requirements.iter().filter(|(_, r)| r.rationale.trim().is_empty()).collect();
    let (_, first) = missing.first()?;
    let title = format!("理由の無い要求が {} 件あります。理由が無いままでよいですか。", missing.len());
    let advice = "なぜそうするかを書く。理由が無いと、後で変えてよいかを判断できない。";
    let point = DecisionPoint::new("R1", &place_of(&first.id), Outside, "requirements の rationale", title, advice);
    Some(point.items(missing.iter().map(|(_, r)| requirement_item(r)).collect()))
}

fn acceptance_count(feature: &Feature, requirement: &Requirement) -> usize {
    feature.acceptance.iter().filter(|a| a.requirement == requirement.id).count()
}

/// R2：受入基準の無い要求。
fn without_acceptance(requirements: &Requirements) -> Option<DecisionPoint> {
    let missing: Vec<_> = requirements.iter().filter(|(f, r)| acceptance_count(f, r) == 0).collect();
    let (_, first) = missing.first()?;
    let title = format!("受入基準の無い要求が {} 件あります。テストで確認しないままでよいですか。", missing.len());
    let advice = "要求が合格になる条件を、受入基準（前提・操作・結果）として書く。";
    let items = missing.iter().map(|(f, r)| {
        DecisionItem::new(format!("{}（{}）", r.id, f.id), format!("要求：{}\n理由：{}", r.ears, or_none(&r.rationale)))
    });
    Some(DecisionPoint::new("R2", &place_of(&first.id), Unobserved, "acceptance", title, advice).items(items.collect()))
}

/// R3：どの要求も関わらない流れ。
fn untouched_flows(spec: &Spec, requirements: &Requirements) -> Option<DecisionPoint> {
    let touched: BTreeSet<&str> = touches(requirements).flat_map(|t| &t.flows).map(String::as_str).collect();
    let flows = spec.flows.iter().map(|f| &f.value).filter(|f| !touched.contains(f.id.as_str()));
    let items: Vec<DecisionItem> = flows.map(|f| DecisionItem::new(format!("{}：{}", f.id, f.title), flow_note(spec, f))).collect();
    if items.is_empty() {
        return None;
    }
    let title = format!("どの要求も関わらない流れが {} 本あります。機能が関わらない流れでよいですか。", items.len());
    let advice = "候補の機能は、流れの経路のコンテキストに関わる要求の多い順に挙げている（そのコンテキストに関わる要求でも、この流れの値を作る・やり取りする・読むとは限らない）。挙げた機能が、その流れの値を作る・やり取りする・読むなら書き漏れなので、その機能の要求の「関わるもの」に流れを書いてもらう。どれもしないなら、このままでよい。";
    Some(DecisionPoint::new("R3", "feat-flows", Choice, TOUCHES, title, advice).items(items))
}

/// 流れの説明。1 行目が項目の見出しにもなるので、関わりそうな機能を先に書く。
fn flow_note(spec: &Spec, flow: &Flow) -> String {
    let route: Vec<String> = flow.steps.iter().map(|s| context_label(spec, &s.context)).collect();
    let mut note = format!("{}\n経路：{}", candidate_features(spec, flow), route.join(" → "));
    if !flow.end_to_end.is_empty() {
        note.push_str("\n通しの約束：");
        flow.end_to_end.iter().for_each(|p| note.push_str(&format!("\n{}：{}", p.id, p.statement)));
    }
    note
}

/// 流れに関わりそうな機能：経路のコンテキストに関わる要求の多い順。
fn candidate_features(spec: &Spec, flow: &Flow) -> String {
    let on_route = |r: &&Requirement| r.touches.as_ref().is_some_and(|t| flow.steps.iter().any(|s| s.context == t.context));
    let counts = spec.features.iter().map(|f| (&f.value, f.value.requirements.iter().filter(on_route).count()));
    let mut candidates: Vec<(&Feature, usize)> = counts.filter(|(_, count)| *count > 0).collect();
    if candidates.is_empty() {
        return "経路のコンテキストに関わる機能はありません".into();
    }
    candidates.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let shown = candidates.iter().take(MOST_CANDIDATES).map(|(f, count)| format!("{}（{}。そのコンテキストに関わる要求 {count} 件）", f.id, f.title));
    let shown = shown.collect::<Vec<_>>().join("、");
    let rest = match candidates.len().saturating_sub(MOST_CANDIDATES) {
        0 => String::new(),
        more => format!("。ほかに {more} 件"),
    };
    format!("照らす候補の機能（コンテキストに関わる要求の多い順）：{shown}{rest}")
}

/// 要求が依存すると書いた契約。廃止した機能仕様の要求は数えない。
fn depended_contracts<'a>(requirements: &'a Requirements) -> BTreeSet<&'a str> {
    let active = requirements.iter().filter(|(f, _)| f.status != "deprecated").filter_map(|(_, r)| r.touches.as_ref());
    active.flat_map(|t| &t.contracts).map(String::as_str).collect()
}

/// R10：どの要求も依存を書いていない、外部の公開契約。廃止した機能仕様の要求は数えない。
fn undepended_contracts(spec: &Spec, requirements: &Requirements) -> Option<DecisionPoint> {
    let (_, first) = requirements.first()?;
    let depended = depended_contracts(requirements);
    let item = |(name, contexts): (&str, Vec<&str>)| {
        let contexts: Vec<String> = contexts.into_iter().map(|c| context_label(spec, c)).collect();
        let contexts = if contexts.is_empty() { "（書かれていない）".to_string() } else { contexts.join("・") };
        DecisionItem::new(name, format!("使うコンテキスト：{contexts}"))
    };
    let items: Vec<DecisionItem> = spec.used_contracts().into_iter().filter(|(name, _)| !depended.contains(name)).map(item).collect();
    if items.is_empty() {
        return None;
    }
    let title = format!("どの機能が依存しているかを書いていない外部の公開契約が {} 件あります。書かずに進めてよいですか。", items.len());
    let advice = "その契約が使えないと満たせない要求の touches の contracts に、契約の名前を書く。どの機能も依存していないなら、このままでよい。";
    Some(DecisionPoint::new("R10", &place_of(&first.id), Unobserved, TOUCHES, title, advice).items(items))
}

/// R11：どの要求も依存を書いていない、動作で使う環境契約。
fn undepended_environments(spec: &Spec, requirements: &Requirements) -> Option<DecisionPoint> {
    let (_, first) = requirements.first()?;
    let depended = depended_contracts(requirements);
    let undepended = spec.environment_contracts().iter().filter(|c| c.is_used_at_runtime() && !depended.contains(c.id.as_str()));
    let items: Vec<DecisionItem> = undepended.map(|c| DecisionItem::new(&c.id, format!("前提：{}", c.statement))).collect();
    if items.is_empty() {
        return None;
    }
    let title = format!("どの機能が依存しているかを書いていない、動作で使う環境契約が {} 件あります。書かずに進めてよいですか。", items.len());
    let advice = "その前提が崩れると満たせない要求の touches の contracts に、環境契約の ID を書く。どの機能も依存していないなら、このままでよい。";
    Some(DecisionPoint::new("R11", &place_of(&first.id), Unobserved, TOUCHES, title, advice).items(items))
}

/// R5：関わるものを書いていない要求。
fn touching_nothing(requirements: &Requirements) -> Option<DecisionPoint> {
    let is_empty = |t: &Touches| t.context.is_empty() && t.elements.is_empty() && t.flows.is_empty() && t.contracts.is_empty();
    let loose: Vec<_> = requirements.iter().filter(|(_, r)| r.touches.as_ref().is_none_or(is_empty)).collect();
    let (_, first) = loose.first()?;
    let title = format!("関わるもの（コンテキスト・要素・流れ）を書いていない要求が {} 件あります。影響範囲をたどれないままでよいですか。", loose.len());
    let advice = "要求が関わるコンテキストと、要素（不変条件・方針など）か流れを、touches に書く。";
    let point = DecisionPoint::new("R5", &place_of(&first.id), Unobserved, TOUCHES, title, advice);
    Some(point.items(loose.iter().map(|(_, r)| requirement_item(r)).collect()))
}

/// R7：安全に関わる語を含む要求。権限を広げる設定を含む要求があれば、それだけを一覧にする。
fn security_related(requirements: &Requirements) -> Option<DecisionPoint> {
    let words_in = |r: &Requirement| -> Vec<SecurityWord> { SECURITY_WORDS.into_iter().filter(|w| r.ears.contains(w.word)).collect() };
    let mut found: Vec<_> = requirements.iter().map(|(f, r)| (*f, *r, words_in(r))).filter(|(_, _, words)| !words.is_empty()).collect();
    // 危険の大きい語を含むものから並べる
    found.sort_by_key(|(_, r, words)| (SECURITY_WORDS.iter().position(|w| *w == words[0]), &r.id));
    let (widening, mentioning): (Vec<_>, Vec<_>) = found.into_iter().partition(|(_, _, words)| words[0].widens_access);
    let only_widening = !widening.is_empty() && !mentioning.is_empty();
    let (count, others) = (widening.len(), mentioning.len());
    let listed = if widening.is_empty() { mentioning } else { widening };
    let (_, first, _) = listed.first()?;
    let title = if only_widening {
        format!("権限を広げる・隔離を無効にする設定を含む要求が {count} 件あります（ほかに、sudo・パスワードなどの語を含む要求が {others} 件）。この内容でよいですか。")
    } else {
        format!("安全に関わる語（権限・パスワードなど）を含む要求が {} 件あります。この内容でよいですか。", listed.len())
    };
    let advice = "共通の理由でまとめて決めた要求でも、権限を広げる・秘密を扱うものは、1 件ずつ見る。一覧は、危うい語（権限の確認を飛ばす・パスワード無しの sudo・特権など）を含むものから並べ、語のまわりだけを出している。上から読み、気になったものだけ、詳細で全文を読む。利用者の環境や秘密が、意図せず外に出たり、広い権限で動いたりしないかを確認する。";
    let shown_words = SECURITY_WORDS.iter().filter(|w| w.widens_access || !only_widening);
    let counts = shown_words.map(|w| (w.label, requirements.iter().filter(|(_, r)| r.ears.contains(w.word)).count()));
    let counts: Vec<String> = counts.filter(|(_, n)| *n > 0).map(|(label, n)| format!("{label} {n} 件")).collect();
    let mut point = DecisionPoint::new("R7", &place_of(&first.id), Outside, "requirements", title, advice)
        .evidence("種類ごとの件数（危うい順。1 件が複数に入ることがある）", counts.join("・"));
    if only_widening {
        let note = format!("ほかに {others} 件（sudo・パスワードなどの語を含むが、権限を広げる設定ではないもの。一覧には出さない。気になれば詳細で読む）");
        point = point.evidence("語を含むだけの要求", note);
    }
    Some(point.items(listed.iter().map(|(f, r, words)| security_item(f, r, words)).collect()))
}

/// 語を含む文を抜き出した項目。語が最初の文に無ければ、何の要求かも書く。
fn security_item(feature: &Feature, requirement: &Requirement, words: &[SecurityWord]) -> DecisionItem {
    let tests = match acceptance_count(feature, requirement) {
        0 => "受入基準なし".to_string(),
        count => format!("受入基準 {count} 件"),
    };
    let names: Vec<&str> = words.iter().map(|w| w.word).collect();
    let word = names[0];
    let ears = &requirement.ears;
    let mut note = format!("該当の箇所：{}", sentence_with(ears, word));
    let first_end = ears.find('。').unwrap_or(ears.len());
    if ears.find(word).is_some_and(|at| at >= first_end) {
        let lead = first_sentence(ears);
        let cut = lead.char_indices().nth(LEAD_LENGTH).map(|(end, _)| format!("{}…", &lead[..end]));
        note.push_str(&format!("\n何の要求か：{}", cut.unwrap_or(lead)));
    }
    DecisionItem::new(format!("{}（{}・{tests}）【{}】", requirement.id, feature.id, names.join("・")), note)
}

/// R9：目的の無い機能仕様。
fn without_purpose(spec: &Spec) -> Option<DecisionPoint> {
    let missing: Vec<&Feature> = spec.features.iter().map(|f| &f.value).filter(|f| f.purpose.trim().is_empty()).collect();
    let place = format!("why-{}", missing.first()?.id);
    let title = format!("目的（何のための機能か）が書かれていない機能仕様が {} 件あります。書かずに進めてよいですか。", missing.len());
    let advice = "機能仕様の YAML に purpose を書く。誰の、どんな困りごとを解くための機能か。要求の理由（rationale）は「なぜそう振る舞うか」で、機能の目的とは別のもの。AI が推測で埋めず、機能を求めた人に聞く。";
    let items = missing.iter().map(|f| DecisionItem::new(&f.id, format!("機能：{}", f.title)));
    Some(DecisionPoint::new("R9", &place, Outside, "機能仕様の purpose", title, advice).items(items.collect()))
}

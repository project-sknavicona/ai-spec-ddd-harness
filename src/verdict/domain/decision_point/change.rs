//! 変更要求の要判断事項：判定の基準の変更・たどれない影響・縮小と削除・原因の種類（C1〜C4）。

use super::DecisionKind::{self, Criterion, Outside, Unobserved};
use super::wording::or_none;
use super::{DecisionItem, DecisionPoint};
use crate::specification::domain::change::Change;
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::impact::origin::ImpactOrigin;
use crate::verdict::domain::impact::{Impact, ImpactSources};

/// id は変更要求の ID。変更要求が無いか、影響範囲を求められなければ、その理由を返す。
pub fn change_points(sources: &ImpactSources, id: &str) -> Result<Vec<DecisionPoint>, String> {
    let spec = sources.spec;
    let change = spec.changes.iter().rfind(|c| c.value.id == id).ok_or_else(|| format!("変更要求 {id} がありません"))?;
    let change = &change.value;
    let impact = Impact::trace(sources, ImpactOrigin::Element(id))?;
    let points = [changed_criteria(spec, change), untraceable(change, &impact), shrinking(change), without_cause(change)];
    Ok(points.into_iter().flatten().collect())
}

fn change_point(rule: &str, change: &Change, kind: DecisionKind, source: &str, title: String, advice: &str) -> DecisionPoint {
    DecisionPoint::new(rule, &format!("chg-{}", change.id), kind, source, title, advice)
}

/// 要素が判定の基準なら、その種類。
fn criterion_kind(spec: &Spec, element: &str) -> Option<&'static str> {
    if spec.flows.iter().any(|f| f.value.end_to_end.iter().any(|p| p.id == element)) {
        return Some("通しの約束");
    }
    if spec.laws.iter().any(|l| l.value.laws.iter().any(|law| law.id == element)) {
        return Some("法則");
    }
    let is_context = spec.context_map.iter().any(|m| m.value.contexts.iter().any(|c| c.name == element));
    is_context.then_some("コンテキスト")
}

/// C1：判定の基準を変える。
fn changed_criteria(spec: &Spec, change: &Change) -> Option<DecisionPoint> {
    let criteria = change.affects.iter().filter_map(|element| Some(DecisionItem::new(element, criterion_kind(spec, element)?)));
    let items: Vec<DecisionItem> = criteria.collect();
    if items.is_empty() {
        return None;
    }
    let title = format!("この変更は、判定の基準（通しの約束・法則・コンテキスト）を {} 件変えます。", items.len());
    let advice = "基準を変えると、これまでの合否が変わる。変える理由が出典にあるかを確認し、`sdh impact` が出す見直し始める工程から確認し直す。";
    Some(change_point("C1", change, Criterion, "affects", title, advice).items(items))
}

/// C2：影響範囲に、たどれない部分がある。
fn untraceable(change: &Change, impact: &Impact) -> Option<DecisionPoint> {
    let parts = &impact.untraceable;
    if parts.is_empty() {
        return None;
    }
    let title = format!("影響範囲に、たどれない部分が {} 件あります。影響が無いとは言えないまま進めてよいですか。", parts.len());
    let advice = "それぞれについて、この変更の影響を代わりにどこで確認するかを決める。";
    let items = parts.iter().map(|part| DecisionItem::new(part, "")).collect();
    Some(change_point("C2", change, Unobserved, "affects", title, advice).items(items))
}

/// C3：仕様を縮小・削除する。
fn shrinking(change: &Change) -> Option<DecisionPoint> {
    let word = match change.kind.as_str() {
        "shrink" => "縮小",
        "remove" => "削除",
        _ => return None,
    };
    let title = format!("この変更は、稼働中の仕様を{word}します（kind: {}）。", change.kind);
    let advice = "いま使っている利用者やほかのシステムが残っていないかを、仕様とコードの外（運用の記録・契約）で確認する。";
    let point = change_point("C3", change, Outside, "kind", title, advice);
    Some(point.evidence("影響する要素", change.affects.join("・")).evidence("理由", or_none(&change.rationale)))
}

/// C4：原因の種類が書いてない。
fn without_cause(change: &Change) -> Option<DecisionPoint> {
    let title = "原因の種類（cause）が書かれていません。".to_string();
    let advice = "出典から、environment（環境の変化）・learning（学習）・correction（初期の要求定義の不備の訂正）のどれかを決めて書く。";
    let point = || change_point("C4", change, Outside, "cause", title, advice).evidence("出典", change.sources.join("・"));
    change.cause.is_empty().then(point)
}

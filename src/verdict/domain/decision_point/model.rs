//! 戦術設計の要判断事項：理由が無い・共通の理由と違う・手本コードが変わった（M1〜M5）。

use super::DecisionKind::{Choice, Outside};
use super::reason_rules::{Element, ReasonedElements};
use super::{DecisionItem, DecisionPoint};
use crate::specification::domain::bundle::Stage;
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::confirmed::SignoffState;

/// 手本コードの宣言のファイル。
const POLESTARS_FILE: &str = "spec/polestars.yaml";
const POLICY: &str = "方針";

/// signoffs は、工程成果物の確認の状態。
pub fn model_points(spec: &Spec, signoffs: &[SignoffState]) -> Vec<DecisionPoint> {
    let mut elements = vec![];
    for model in spec.models.iter().map(|m| &m.value) {
        let invariants = model.aggregates.iter().flat_map(|a| &a.invariants);
        elements.extend(invariants.map(|i| Element { kind: "不変条件", id: &i.id, rationale: &i.rationale, text: &i.statement }));
        elements.extend(model.policies.iter().map(|p| Element { kind: POLICY, id: &p.id, rationale: &p.rationale, text: &p.statement }));
    }
    let elements = ReasonedElements::new(spec, elements);
    let points = [
        without_reason(&elements),
        changed_polestars(spec, signoffs),
        elements.commonly_decided("M4"),
        elements.otherwise_decided("M5", place_of),
        elements.differently_decided("M2", "rationale", place_of, |e| if e.kind == POLICY { POLICY } else { "ルール" }),
    ];
    points.into_iter().flatten().collect()
}

fn place_of(id: &str) -> String {
    if id.starts_with("POL-") { format!("pol-{id}") } else { format!("inv-{id}") }
}

/// M1：理由の無い不変条件・方針。
fn without_reason(elements: &ReasonedElements) -> Option<DecisionPoint> {
    let missing = elements.without_reason();
    let title = format!("理由の無い不変条件・方針が {} 件あります。理由が無いままでよいですか。", missing.len());
    let advice = "なぜそう決めたかを書く。理由が無いと、後で変えてよいかを判断できない。";
    let point = DecisionPoint::new("M1", &place_of(missing.first()?.id), Outside, "rationale", title, advice);
    Some(point.items(missing.iter().map(|e| DecisionItem::new(e.id, "")).collect()))
}

/// M3：手本コードが、前回の確認から変わった。
fn changed_polestars(spec: &Spec, signoffs: &[SignoffState]) -> Option<DecisionPoint> {
    let polestars = spec.polestars.as_ref()?;
    let model = signoffs.iter().find(|s| s.bundle.stage() == Stage::Model)?;
    if !model.changed.iter().any(|file| file == POLESTARS_FILE) {
        return None;
    }
    let title = "手本コード（真似てよいコード）が、前回の承認から変わりました。この手本でよいですか。".to_string();
    let advice = "これから書くコードは手本コードの形と同じになる。手本にする型とコードが、意図したものかを確認する。";
    let items = polestars.value.polestars.iter().map(|p| DecisionItem::new(&p.pattern, &p.path));
    Some(DecisionPoint::new("M3", "sec-polestars", Choice, &polestars.path, title, advice).items(items.collect()))
}

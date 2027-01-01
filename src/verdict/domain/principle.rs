//! 受入基準を持つ要求が 1 件も参照していない確定した原則（POL-0X9R4KJ7）。
//! 判定の法則が使う。承諾できるかの確認（confirmation）は、[`crate::verdict::application::principles`] から呼ぶ。

use crate::specification::domain::spec::Spec;

type PrincipleId = crate::specification::domain::principle::PrincipleId;

/// confirmed のうち、受入基準を持つ要求が参照していないもの（confirmed の順）。
pub fn unchecked_principles(spec: &Spec, confirmed: &[PrincipleId]) -> Vec<PrincipleId> {
    let checked: Vec<&String> = spec
        .features
        .iter()
        .flat_map(|feature| {
            let has_acceptance = |id: &str| feature.value.acceptance.iter().any(|a| a.requirement == id);
            feature.value.requirements.iter().filter(move |r| has_acceptance(&r.id)).flat_map(|r| &r.principles)
        })
        .collect();
    confirmed.iter().filter(|id| !checked.iter().any(|written| id.is_referred_by(written))).cloned().collect()
}

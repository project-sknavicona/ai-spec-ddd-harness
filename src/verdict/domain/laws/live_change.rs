//! SPEC-LIVE-CHANGE：基点で稼働中だった要素が、変更要求なしに変わっていないか。

use std::collections::BTreeSet;

use super::live_element::{Element, elements, shown_name};
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::position::Position;
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// 基点を要する法則が、基点の無いときに未観測として出す理由。
pub const NO_BASE: &str = "比較する基点が無い（sdh check --base <基点> で確認する）";

pub fn check(input: &JudgeInput) -> LawOutcome {
    let Some(base) = input.base_spec() else {
        return LawOutcome { unobserved: vec![Unobserved::new("稼働中の仕様の変更（SPEC-LIVE-CHANGE）", NO_BASE)], ..Default::default() };
    };
    let affected: BTreeSet<&str> = input.spec.changes.iter().flat_map(|c| &c.value.affects).map(String::as_str).collect();
    let is_requested = |element: &Element| element.names.iter().any(|name| affected.contains(name.as_str()));
    let (before, after) = (elements(base), elements(&input.spec));
    let mut out = LawOutcome::default();
    for (key, old) in before.iter().filter(|(_, old)| old.live && !is_requested(old)) {
        match after.get(key) {
            Some(new) if new.content == old.content => {}
            Some(new) => out.findings.push(finding(key, "変わっています", &new.at)),
            // 含む要素ごと消えたら、含む要素だけを指摘する
            None if old.parent.as_ref().is_some_and(|parent| !after.contains_key(parent)) => {}
            None => out.findings.push(finding(key, "消えています", &old.at)),
        }
    }
    // 稼働中の要素の中に足したもの。内容を分けて比べるので、含む要素の違いには出ない。
    // 不変条件の追加は指摘しない（0.9.19 と同じ）
    for (key, new) in after.iter().filter(|(key, new)| !before.contains_key(*key) && !key.starts_with("INV-") && !is_requested(new)) {
        let Some(parent) = new.parent.as_ref().filter(|parent| before.get(*parent).is_some_and(|p| p.live)) else { continue };
        out.findings.push(finding(parent, &format!("変わっています（{} を追加）", shown_name(key)), &new.at));
    }
    out
}

fn finding(key: &str, what: &str, at: &Position) -> Finding {
    let message = format!("稼働中の {} が、変更要求なしに{what}", shown_name(key));
    let question = "この変更は、どの観測記録か課題から来ていますか。変更要求（spec/changes/CHG-*.yaml）の affects に書きますか";
    Finding::error("SPEC-LIVE-CHANGE", message, question).at([at])
}

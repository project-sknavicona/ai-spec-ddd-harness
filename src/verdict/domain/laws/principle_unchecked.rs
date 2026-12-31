//! PRINCIPLE-UNCHECKED：確定した原則を、受入基準を持つ要求が参照しているか（POL-0X9R4KJ7）。
//! 原則の候補は対象にしない。

use crate::specification::domain::principle::{PRINCIPLES_FILE, PrincipleId};
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;
use crate::verdict::domain::principle::unchecked_principles;

pub fn check(input: &JudgeInput) -> LawOutcome {
    let unchecked: Vec<PrincipleId> = unchecked_principles(&input.spec, &input.confirmed_principles);
    let findings = unchecked
        .iter()
        .map(|id| {
            let message = format!("原則 {} を、受入基準を持つ要求が 1 件も参照していません", id.as_str());
            let question = "この原則を参照する要求と受入基準を追加しますか";
            let at = input.spec.position_of_id(id.as_str(), PRINCIPLES_FILE);
            Finding::warning("PRINCIPLE-UNCHECKED", message, question).at([at.to_string()])
        })
        .collect();
    LawOutcome { findings, ..Default::default() }
}

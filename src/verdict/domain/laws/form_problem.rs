//! 仕様の形の法則：SPEC-SCHEMA・SPEC-ID・SPEC-RATIONALE。
//! 誤りは specification が見つけているので、指摘の形にするだけである。

use crate::specification::domain::position::{LAW_ID, LAW_RATIONALE, LAW_SCHEMA};
use crate::verdict::domain::deferred::MissingName;
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

pub fn schema(input: &JudgeInput) -> LawOutcome {
    findings(input, LAW_SCHEMA, "形式（02）どおりに直せますか。形式に無い書き方が要るなら、形式のバージョンを上げる提案をしますか")
}

pub fn id(input: &JudgeInput) -> LawOutcome {
    findings(input, LAW_ID, "参照先の名前か ID を変えましたか。重複しているなら、どちらが正しい要素ですか")
}

pub fn rationale(input: &JudgeInput) -> LawOutcome {
    findings(input, LAW_RATIONALE, "なぜそう決めたのですか。理由が分からなくなると、30 年後に誰も変えられなくなります")
}

fn findings(input: &JudgeInput, law: &str, question: &str) -> LawOutcome {
    let mut out = LawOutcome::default();
    for problem in input.problems.iter().filter(|p| p.law == law) {
        let finding = Finding::error(law, problem.message.clone(), question).at([&problem.at]);
        if problem.is_missing_value_object {
            out.add_missing_name(input, MissingName::ValueObject, finding);
        } else {
            out.findings.push(finding);
        }
    }
    out
}

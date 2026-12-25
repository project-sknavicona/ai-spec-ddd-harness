//! 判定の入口。

use crate::foundation::domain::digest::sha256_labeled;
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::bundle::Stage;
use crate::verdict::domain::decision_link::link_decisions;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::{LawOutcome, run_laws};
use crate::verdict::domain::report::{FieldInfo, NON_CLAIMS, Report};
use crate::verdict::domain::waiver::apply_waivers;

/// 入力の値だけから、判定の結果を求める。同じ入力なら、いつも同じ結果になる。
pub fn judge(input: &JudgeInput) -> Report {
    // 未観測は、観測・法則・受容・形を検査していないファイルの順に並べる
    let mut outcome = LawOutcome { unobserved: input.observed.unobserved.clone(), ..Default::default() };
    outcome.extend(run_laws(input));
    apply_waivers(&input.waivers, input.today.as_deref(), &mut outcome);
    link_decisions(&input.spec, &input.observed.facts, &mut outcome.findings);
    let unformatted = "format が無いので、形を検査していない（形は 02 の quality.yaml・operations.yaml）";
    outcome.unobserved.extend(input.spec.unformatted.iter().map(|file| Unobserved::new(file, unformatted)));
    Report::new(field_info(input), outcome, non_claims(input))
}

fn field_info(input: &JudgeInput) -> FieldInfo {
    let Some(field) = &input.spec.field else { return FieldInfo::default() };
    let mut contexts = field.value.contexts.clone();
    contexts.sort();
    FieldInfo {
        examined: input.is_confirmed(Stage::Field),
        approved: input.is_confirmed(Stage::Model),
        digest: sha256_labeled(&field.content),
        contexts,
    }
}

fn non_claims(input: &JudgeInput) -> Vec<String> {
    let out_of_field = input.spec.field.iter().flat_map(|f| &f.value.out_of_field);
    NON_CLAIMS.iter().map(|c| c.to_string()).chain(out_of_field.map(|o| format!("検査対象外：{}（{}）", o.item, o.reason))).collect()
}

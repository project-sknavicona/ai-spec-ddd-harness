//! THRESHOLD-CHANGE：観測記録の測った値が目標のしきい値を外れたのに、その観測記録を出典にした変更要求が無いか。

use std::collections::BTreeSet;

use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::target::with_unit;
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

pub fn check(input: &JudgeInput) -> LawOutcome {
    let spec = &input.spec;
    let mut out = LawOutcome::default();
    let in_use = |status: &str| status != "deprecated";
    for (file, target) in spec.targets().filter(|(_, t)| in_use(&t.status) && !t.id.is_empty() && t.measured_by.trim().is_empty()) {
        out.unobserved.push(Unobserved::new(format!("{}（{file}）", target.id), "測る手段（measured_by）が無い"));
    }
    let sources: BTreeSet<&String> = spec.changes.iter().flat_map(|c| &c.value.sources).collect();
    for record in &spec.observations {
        let id = &record.value.id;
        for measured in &record.value.measurements {
            // 無い目標は、SPEC-ID が指摘する
            let Some((file, target)) = spec.targets().find(|(_, t)| t.id == measured.target).filter(|(_, t)| in_use(&t.status)) else { continue };
            let Some(threshold) = target.threshold.as_ref().filter(|t| t.min.is_some() || t.max.is_some()) else {
                let reason = "目標にしきい値（threshold）が無いので、外れたかを判定できない";
                out.unobserved.push(Unobserved::new(format!("{id} の測った値（{}）", target.id), reason));
                continue;
            };
            let excess = threshold.excess(measured.value);
            if excess <= 0.0 || sources.contains(id) {
                continue;
            }
            let message = format!(
                "観測記録 {id} の測った値 {}が、{} のしきい値（{}）を外れていますが、この観測記録を出典にした変更要求がありません",
                with_unit(measured.value, &target.unit),
                target.id,
                threshold.text(&target.unit)
            );
            let question = format!(
                "この外れに、仕様を変えて対応しますか。対応するなら、変更要求を起こしますか（sdh new change --source {id} --affects <要素>）。しきい値のほうが現実に合っていないなら、目標を見直しますか"
            );
            let trace = [spec.position_of_id(id, &record.path), spec.position_of_id(&target.id, file)];
            out.findings.push(Finding { degree: excess, ..Finding::warning("THRESHOLD-CHANGE", message, question).at(trace) });
        }
    }
    out
}

//! 外部のシステムとの約束の法則：EXTERNAL-SNAPSHOT。
//!
//! 外部のシステムはソースを観測できない（視野の外）。代わりに相手の仕様書の写しを spec/external/ に置き、
//! 仕様（context-map.yaml の external）に、前提にする版と写しの指紋を書く。
//! 写しを取り直して中身が変わったのに、仕様が追従していなければ指摘する。相手の約束を解釈するのは人（01 の P7）。

use super::{Input, Law, Result};
use crate::report::{self, Finding};
use crate::spec::{Pos, external_snapshot_path_ok};

pub(super) struct ExternalSnapshot;

impl Law for ExternalSnapshot {
    fn id(&self) -> &str {
        "EXTERNAL-SNAPSHOT"
    }

    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let Some(cm) = &input.spec.context_map else { return res };
        for c in &cm.value.contexts {
            let Some(e) = &c.external else { continue };
            if e.snapshot.is_empty() || e.digest.is_empty() || !external_snapshot_path_ok(&e.snapshot) {
                continue; // 書き漏れ・置き場所の誤りは SPEC-SCHEMA が指摘する
            }
            let pos = input
                .spec
                .name_pos
                .get(&format!("context:{}", c.name))
                .cloned()
                .unwrap_or(Pos { file: cm.path.clone(), line: 0 })
                .to_string();
            // この外部を上流にする関係。相手の変更は、ここから下流へ及ぶ
            let rels: Vec<&str> = cm.value.relations.iter().filter(|r| r.upstream == c.name).map(|r| r.id.as_str()).collect();
            let impact = if rels.is_empty() {
                "この外部を上流にする関係がありません。影響する範囲は、人が確かめてください".to_string()
            } else {
                format!("影響する範囲は {} で分かります", rels.iter().map(|r| format!("sdh impact {r}")).collect::<Vec<_>>().join("・"))
            };
            match input.spec.snapshots.get(&e.snapshot) {
                Some(Some(actual)) if *actual == e.digest => {}
                Some(Some(actual)) => res.findings.push(Finding {
                    law: "EXTERNAL-SNAPSHOT".into(),
                    gap: report::GAP_SPEC.into(),
                    severity: report::SEVERITY_ERROR.into(),
                    degree: 1.0,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: format!(
                        "外部 {}（{}）の写し {} が、仕様が前提にしているものと違います（仕様：版 {}・{}、写し：{}）",
                        c.name, e.provider, e.snapshot, e.version, e.digest, actual
                    ),
                    question: format!(
                        "相手の約束の何が変わりましたか。変わった所を確かめ、context-map.yaml の version・uses・digest を直しますか。{impact}"
                    ),
                    trace: vec![pos, e.snapshot.clone()],
                    ..Default::default()
                }),
                _ => res.findings.push(Finding {
                    law: "EXTERNAL-SNAPSHOT".into(),
                    gap: report::GAP_SPEC.into(),
                    severity: report::SEVERITY_ERROR.into(),
                    degree: 1.0,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: format!("外部 {}（{}）の写し {} がありません", c.name, e.provider, e.snapshot),
                    question: "相手の仕様書を取得して、この場所に置きますか。置き場所を変えたなら、snapshot を直しますか".into(),
                    trace: vec![pos],
                    ..Default::default()
                }),
            }
        }
        res
    }
}

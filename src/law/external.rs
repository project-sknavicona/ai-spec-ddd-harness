//! 外部のシステムとの約束の法則：EXTERNAL-SNAPSHOT。
//!
//! 外部のシステムはソースを観測できない（視野の外）。代わりに相手の仕様書の写しを spec/external/ に置き、
//! 仕様（context-map.yaml の external）に、前提にする版と写しの指紋を書く。
//! 写しを取り直して中身が変わったのに、仕様が追従していなければ指摘する。相手の約束を解釈するのは人（01 の P7）。

use super::{Input, Law, Result};
use crate::fact::Fact;
use crate::report::Unobserved;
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

// ---- EXTERNAL-ACL-FIELDS ----

/// 外部のシステムの約束の項目（uses の fields）を、翻訳する層の型（uses の type）の項目と照合する。
///   - 約束の項目を型が持っていなければエラー（相手から受け取る・相手に渡す値が欠ける）。
///   - 約束に無い項目を型が持っていれば警告（約束の書き漏れか、相手に無い値を当てにしている）。
/// 名前は、大文字と小文字、_ と - を区別せずに比べる（order_id・orderId・OrderID は同じ）。
/// 型に送受信の名前（Go の json タグ・@JsonProperty・serde の rename・Field の alias）があれば、そちらで比べる。
/// 型の書き方（string・integer など）は比べない（言語ごとに型の名前が違うため）。
pub(super) struct ExternalAclFields;

/// 比べるための名前：小文字にし、_ と - を除く。
fn norm(s: &str) -> String {
    s.chars().filter(|c| *c != '_' && *c != '-').flat_map(|c| c.to_lowercase()).collect()
}

impl Law for ExternalAclFields {
    fn id(&self) -> &str {
        "EXTERNAL-ACL-FIELDS"
    }

    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let Some(cm) = &input.spec.context_map else { return res };
        for c in &cm.value.contexts {
            let Some(e) = &c.external else { continue };
            let pos = input.spec.name_pos.get(&format!("context:{}", c.name)).cloned().unwrap_or(Pos { file: cm.path.clone(), line: 0 }).to_string();
            for u in &e.uses {
                if u.r#type.is_empty() || u.fields.is_empty() {
                    continue;
                }
                let types: Vec<&Fact> = input.facts.iter().filter(|f| f.predicate == "declares_type" && f.str_value("name") == u.r#type).collect();
                if types.is_empty() {
                    res.unobserved.push(Unobserved {
                        what: format!("外部 {} の {} の項目と、型 {} の照合（EXTERNAL-ACL-FIELDS）", c.name, u.name, u.r#type),
                        reason: "視野のコードに、この名前の型が見つからない（まだ書いていないか、望遠鏡で読めない言語）".into(),
                    });
                    continue;
                }
                for t in types {
                    let record = input.facts.iter().find(|f| f.predicate == "declares_record" && f.subject == t.subject);
                    let Some(record) = record else {
                        res.unobserved.push(Unobserved {
                            what: format!("外部 {} の {} の項目と、型 {}（{}）の照合（EXTERNAL-ACL-FIELDS）", c.name, u.name, u.r#type, t.content.evidence.source),
                            reason: "型の項目を読めない（項目を持つ形の型でないか、項目を読めない言語。項目を読めるのは Go・Java・TypeScript・Python・Rust）".into(),
                        });
                        continue;
                    };
                    let code: Vec<&Fact> = input.facts.iter().filter(|f| f.predicate == "declares_field" && f.subject == t.subject).collect();
                    let key = |f: &Fact| -> String {
                        let w = f.str_value("wire");
                        norm(if w.is_empty() { f.str_value("name") } else { w })
                    };
                    let missing: Vec<&str> = u.fields.iter().filter(|sf| !code.iter().any(|cf| key(cf) == norm(&sf.name))).map(|sf| sf.name.as_str()).collect();
                    let extra: Vec<&Fact> = code.iter().copied().filter(|cf| !u.fields.iter().any(|sf| norm(&sf.name) == key(cf))).collect();
                    if !missing.is_empty() {
                        res.findings.push(Finding {
                            law: "EXTERNAL-ACL-FIELDS".into(),
                            gap: report::GAP_INNER.into(),
                            severity: report::SEVERITY_ERROR.into(),
                            degree: missing.len() as f64,
                            strength: report::STRENGTH_VERIFIED.into(),
                            message: format!(
                                "外部 {} の {} の項目 {} を、翻訳する層の型 {} が持っていません",
                                c.name,
                                u.name,
                                missing.join("・"),
                                u.r#type
                            ),
                            question: "型に項目を足しますか。相手の約束から項目が消えたなら、context-map.yaml の uses を直しますか".into(),
                            facts: vec![t.id.clone(), record.id.clone()],
                            trace: vec![pos.clone(), record.content.evidence.source.clone()],
                            ..Default::default()
                        });
                    }
                    for cf in extra {
                        res.findings.push(Finding {
                            law: "EXTERNAL-ACL-FIELDS".into(),
                            gap: report::GAP_INNER.into(),
                            severity: report::SEVERITY_WARNING.into(),
                            degree: 1.0,
                            strength: report::STRENGTH_VERIFIED.into(),
                            message: format!(
                                "翻訳する層の型 {} の項目 {} は、外部 {} の {} の約束（uses の fields）にありません",
                                u.r#type,
                                cf.str_value("name"),
                                c.name,
                                u.name
                            ),
                            question: "相手の約束にある項目なら、uses の fields に足しますか。相手に無い値なら、この型から外しますか".into(),
                            facts: vec![cf.id.clone()],
                            trace: vec![cf.content.evidence.source.clone(), pos.clone()],
                            ..Default::default()
                        });
                    }
                }
            }
        }
        res
    }
}

//! 外部のシステムとの約束の法則：EXTERNAL-SNAPSHOT。
//!
//! 外部のシステムはソースを観測できない（検査範囲の外）。代わりに相手の仕様書の写しを spec/external/ に置き、
//! 仕様（context-map.yaml の external）に、前提にする版と写しのハッシュ値を書く。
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
                "この外部を上流にする関係がありません。影響する範囲は、人が確認してください".to_string()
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
                        "外部 {}（{}）のコピー {} が、仕様が前提にしているものと違います（仕様：バージョン {}・{}、コピー：{}）",
                        c.name, e.provider, e.snapshot, e.version, e.digest, actual
                    ),
                    question: format!(
                        "相手の約束の何が変わりましたか。変わった所を確認し、context-map.yaml の version・uses・digest を直しますか。{impact}"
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
                    message: format!("外部 {}（{}）のコピー {} がありません", c.name, e.provider, e.snapshot),
                    question: "相手の仕様書を取得して、この場所に置きますか。保存場所を変えたなら、snapshot を直しますか".into(),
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
                    // 未観測にすると、型の名前を変えたときに照合が黙って止まるので、警告にする
                    res.findings.push(Finding {
                        law: "EXTERNAL-ACL-FIELDS".into(),
                        gap: report::GAP_INNER.into(),
                        severity: report::SEVERITY_WARNING.into(),
                        degree: 1.0,
                        strength: report::STRENGTH_VERIFIED.into(),
                        message: format!("外部 {} の {} の項目をやり取りする型 {} が、検査範囲のコードに見つかりません。項目を照合していません", c.name, u.name, u.r#type),
                        question: "型をまだ書いていませんか。型の名前を変えたなら、uses の type を直しますか。コード解析で読めない言語なら、受け容れますか（sdh accept）".into(),
                        trace: vec![pos.clone()],
                        ..Default::default()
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
                            question: "型に項目を追加しますか。相手の約束から項目が消えたなら、context-map.yaml の uses を直しますか".into(),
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
                            question: "相手の約束にある項目なら、uses の fields に追加しますか。相手に無い値なら、この型から削除しますか".into(),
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

// ---- EXTERNAL-PUBLISHED ----

/// 写しが ほかの案件の model.yaml のとき、uses を、その公開するイベント（published: true）と照合する。
///   - uses の name が、契約のイベント（`名前` か `コンテキスト.名前`）に無い：エラー
///   - uses の fields の項目が、イベントに無い・型が違う：エラー
///   - uses の version が、イベントの版と違う：エラー（相手が版を上げた。中身の変化を確かめる）
pub(super) struct ExternalPublished;

impl Law for ExternalPublished {
    fn id(&self) -> &str {
        "EXTERNAL-PUBLISHED"
    }

    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let Some(cm) = &input.spec.context_map else { return res };
        for c in &cm.value.contexts {
            let Some(e) = &c.external else { continue };
            let Some(evs) = input.spec.published.get(&e.snapshot) else { continue };
            let pos = input.spec.name_pos.get(&format!("context:{}", c.name)).cloned().unwrap_or(Pos { file: cm.path.clone(), line: 0 }).to_string();
            let mut err = |message: String, question: &str| {
                res.findings.push(Finding {
                    law: "EXTERNAL-PUBLISHED".into(),
                    gap: report::GAP_SPEC.into(),
                    severity: report::SEVERITY_ERROR.into(),
                    degree: 1.0,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message,
                    question: question.into(),
                    trace: vec![pos.clone(), e.snapshot.clone()],
                    ..Default::default()
                });
            };
            for u in &e.uses {
                let found: Vec<&crate::published::Event> = evs.iter().filter(|ev| ev.name == u.name || ev.qualified() == u.name).collect();
                let ev = match found.as_slice() {
                    [] => {
                        let names: Vec<String> = evs.iter().map(|ev| ev.qualified()).collect();
                        err(
                            format!("外部 {} の {} は、相手の公開するイベントにありません（公開しているのは {}）", c.name, u.name, if names.is_empty() { "なし".to_string() } else { names.join("・") }),
                            "相手が公開をやめたか、名前を変えましたか。使う先を直しますか",
                        );
                        continue;
                    }
                    [one] => *one,
                    many => {
                        let names: Vec<String> = many.iter().map(|ev| ev.qualified()).collect();
                        err(
                            format!("外部 {} の {} に当たるイベントが、相手の公開するイベントに複数あります（{}）", c.name, u.name, names.join("・")),
                            "どのイベントを使いますか。name を「コンテキスト.名前」の形で書きますか",
                        );
                        continue;
                    }
                };
                if let Some(v) = u.version
                    && v != ev.version
                {
                    err(
                        format!("外部 {} の {} のバージョンが、前提の {} から {} に変わっています", c.name, ev.qualified(), v, ev.version),
                        "相手の変更の内容を確認しましたか。使う項目に影響が無ければ、uses の version を上げますか",
                    );
                }
                for f in &u.fields {
                    match ev.fields.iter().find(|(n, _)| *n == f.name) {
                        None => err(
                            format!("外部 {} の {} の項目 {} は、相手の公開するイベントにありません", c.name, ev.qualified(), f.name),
                            "相手が項目を削除したか、名前を変えましたか。翻訳する層と uses を直しますか",
                        ),
                        Some((_, t)) if *t != f.r#type => err(
                            format!("外部 {} の {} の項目 {} の型が、前提の {} ではなく {} です", c.name, ev.qualified(), f.name, f.r#type, t),
                            "相手が型を変えましたか。翻訳する層と uses を直しますか",
                        ),
                        Some(_) => {}
                    }
                }
            }
        }
        res
    }
}

// ---- EXTERNAL-REFRESH ----

/// 外部の写しを取り直す手立てがあるかを見る。無ければ、相手の変更に気づけないまま進むので警告にする。
///   - 取得元（source）が無い外部
///   - 取得元はあるのに、取り直すワークフロー（templates/github/sdh-external.yml を写したもの）が無い
/// 人が手で取り直すと決めたなら、理由を付けて受け容れる（sdh accept）。
pub(super) struct ExternalRefresh;

impl Law for ExternalRefresh {
    fn id(&self) -> &str {
        "EXTERNAL-REFRESH"
    }

    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let Some(cm) = &input.spec.context_map else { return res };
        let mut sourced = vec![];
        for c in &cm.value.contexts {
            let Some(e) = &c.external else { continue };
            let pos = input.spec.name_pos.get(&format!("context:{}", c.name)).cloned().unwrap_or(Pos { file: cm.path.clone(), line: 0 }).to_string();
            if e.source.is_empty() {
                res.findings.push(Finding {
                    law: "EXTERNAL-REFRESH".into(),
                    gap: report::GAP_SPEC.into(),
                    severity: report::SEVERITY_WARNING.into(),
                    degree: 1.0,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: format!("外部 {} に、コピーの取得元（source）がありません。コピーが自動で取り直されず、相手の変更に気づけません", c.name),
                    question: "相手の仕様書の取得元（URL）を source に書きますか。人が手で取り直すと決めたなら、その理由で受け容れますか（sdh accept）".into(),
                    trace: vec![pos.clone()],
                    ..Default::default()
                });
            } else {
                sourced.push(pos);
            }
        }
        if !sourced.is_empty() && input.spec.refresh_workflow.is_none() {
            res.findings.push(Finding {
                law: "EXTERNAL-REFRESH".into(),
                gap: report::GAP_SPEC.into(),
                severity: report::SEVERITY_WARNING.into(),
                degree: sourced.len() as f64,
                strength: report::STRENGTH_VERIFIED.into(),
                message: "外部のコピーを取り直すワークフローがありません（.github/workflows/ の中に、sdh external list を呼ぶものが無い）。コピーが取り直されず、相手の変更に気づけません".into(),
                question: "templates/github/sdh-external.yml を .github/workflows/ にコピーしますか。ほかの CI で取り直すなら、その理由で受け容れますか（sdh accept）".into(),
                trace: vec![sourced[0].clone()],
                ..Default::default()
            });
        }
        res
    }
}

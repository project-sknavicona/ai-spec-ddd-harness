//! 法則。法則は観測事実（と仕様）を読んで指摘を返すだけで、観測事実を作らない（03 の「法則」）。

mod external;
mod flowcalc;
mod flowlaws;
mod inner;
mod project;
mod speclaws;
mod statelaws;

use std::collections::BTreeMap;

use crate::fact::Fact;
use crate::report::{self, Finding, Unobserved};
use crate::signoff;
use crate::spec::{Pos, Problem, Spec};
use crate::visual;

pub use flowlaws::ASSUME_FLOWS_COMPLETE;
pub use project::{polestar_clean, project_laws};
pub use speclaws::DETAIL_DIR;

/// 法則に渡すもの。
pub struct Input<'a> {
    pub spec: &'a Spec,
    /// 基点の仕様（sdh check --base のときだけ）
    pub base: Option<&'a Spec>,
    pub facts: &'a [Fact],
    /// 読み込みと形の検査で見つかった問題
    pub problems: &'a [Problem],
    /// テストを読むコード解析を実行したか。実行していなければ、受入基準とテストの結び付きは未観測。
    pub tests_read: bool,
    /// 目視のファイルの各行を確かめた結果。
    pub visual: &'a [visual::Entry],
    /// 工程成果物ごとの審査・承認の状態。
    pub signoffs: &'a [signoff::State],
}

/// 1 本の法則。
pub trait Law {
    fn id(&self) -> &str;
    fn check(&self, input: &Input) -> Result;
}

/// 法則の判定の結果。指摘に加えて、判定できなかった範囲（未観測）と、判定の前提（仮定）を返す。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Result {
    pub findings: Vec<Finding>,
    pub unobserved: Vec<Unobserved>,
    pub assumptions: Vec<String>,
}

/// 組み込みの法則の ID の一覧（03 の「組み込みの法則（初版）」）。
pub const BUILTIN: &[&str] = &[
    "SPEC-SCHEMA",
    "SPEC-ID",
    "SPEC-RATIONALE",
    "SPEC-LIVE-CHANGE",
    "SPEC-BLUR",
    "LAYER-DIRECTION",
    "CONTEXT-BOUNDARY",
    "MODEL-CODE-NAME",
    "CARRIES-TYPE",
    "GLOSSARY-CODE-NAME",
    "AC-TEST",
    "CONTRACT-VERSION",
    "EXTERNAL-SNAPSHOT",
    "EXTERNAL-ACL-FIELDS",
    "EXTERNAL-PUBLISHED",
    "EXTERNAL-REFRESH",
    "STATE-UNDECLARED",
    "STATE-UNREACHABLE",
    "STATE-DEAD-END",
    "FLOW-PAIR",
    "FLOW-THROUGH",
    "FLOW-UNTRANSLATED",
    "ROUTE-CONSISTENT",
    "ROUTE-DECL",
    "POLESTAR-CLEAN",
    "VISUAL-STALE",
    "DETAIL-REF",
    "DETAIL-STALE",
    "SIGNOFF-STALE",
    "THRESHOLD-CHANGE",
];

/// 組み込みの法則の短い説明（03 の「組み込みの法則（初版）」の表の内容）。SARIF の規則の説明に使う。
pub fn builtin_title(id: &str) -> Option<&'static str> {
    Some(match id {
        "SPEC-SCHEMA" => "仕様の形が形式どおりか",
        "SPEC-ID" => "ID の形・重複・再利用と、参照先があるか",
        "SPEC-RATIONALE" => "要求・不変条件・方針・変換に理由があるか",
        "SPEC-LIVE-CHANGE" => "稼働中の仕様が、変更要求なしに変わっていないか",
        "SPEC-BLUR" => "仕様が曖昧でないか（順序の言葉・検証できない語）",
        "LAYER-DIRECTION" => "層の依存の向き（ドメイン層は他の層に依存しない）",
        "CONTEXT-BOUNDARY" => "関係を宣言していないコンテキストへの依存が無いか",
        "MODEL-CODE-NAME" => "仕様の集約・値オブジェクトの名前と、コードの型の名前が一致するか",
        "CARRIES-TYPE" => "別のコンテキストのドメイン層の型を使うとき、その型が関係の運ぶ値（carries）にあるか",
        "GLOSSARY-CODE-NAME" => "用語集の code_name と、コードの型の名前が一致するか",
        "AC-TEST" => "受入基準ごとに、それを名前に持つテストがあるか",
        "CONTRACT-VERSION" => "公開するイベントの内容が変わったのに、バージョンが上がっていないか",
        "EXTERNAL-SNAPSHOT" => "外部のシステムの約束のコピーが、仕様が前提にしているハッシュ値と一致するか",
        "EXTERNAL-ACL-FIELDS" => "外部のシステムの約束の項目を、翻訳する層の型が持っているか",
        "EXTERNAL-PUBLISHED" => "外部のシステムの約束（uses）が、ほかの案件の model.yaml の公開するイベントと合っているか",
        "EXTERNAL-REFRESH" => "外部のコピーを取り直す手立て（取得元と、取り直すワークフロー）があるか",
        "STATE-UNDECLARED" => "遷移と終端の状態が、宣言した状態だけを指しているか",
        "STATE-UNREACHABLE" => "最初の状態から到達できない状態が無いか",
        "STATE-DEAD-END" => "終端でないのに、出る遷移の無い状態が無いか",
        "FLOW-PAIR" => "変換の from・to が、両側のモデルの規約と一致しているか",
        "FLOW-THROUGH" => "流れに沿って変換を接続し、通しの約束が成り立つか",
        "FLOW-UNTRANSLATED" => "流れが運ぶ値の規約が、変換の宣言なしに変わっていないか",
        "ROUTE-CONSISTENT" => "同じ 2 つのコンテキストを結ぶ経路ごとの変換の結果が一致するか",
        "ROUTE-DECL" => "同じ関係に、互いに矛盾する変換が宣言されていないか",
        "POLESTAR-CLEAN" => "手本コードが、ほかの法則に違反していないか",
        "VISUAL-STALE" => "AI の目視のハッシュ値が今のソースと一致するか",
        "DETAIL-REF" => "AI の領域の derives_from が、人の領域にある要素を指しているか",
        "DETAIL-STALE" => "AI の領域の derives_from のハッシュ値が、今の人の領域と一致するか",
        "SIGNOFF-STALE" => "記録のある審査・承認が失効していないか",
        "THRESHOLD-CHANGE" => "目標のしきい値を外れた観測記録に、変更要求があるか",
        _ => return None,
    })
}

/// この版の sdh コマンドで実装済みの法則。
pub fn implemented() -> Vec<Box<dyn Law>> {
    vec![
        Box::new(ProblemLaw {
            id: "SPEC-SCHEMA",
            question: "形式（02）どおりに直せますか。形式に無い書き方が要るなら、形式のバージョンを上げる提案をしますか",
        }),
        Box::new(ProblemLaw {
            id: "SPEC-ID",
            question: "参照先の名前か ID を変えましたか。重複しているなら、どちらが正しい要素ですか",
        }),
        Box::new(ProblemLaw {
            id: "SPEC-RATIONALE",
            question: "なぜそう決めたのですか。理由が分からなくなると、30 年後に誰も変えられなくなります",
        }),
        Box::new(flowlaws::FlowPair),
        Box::new(flowlaws::FlowUntranslated),
        Box::new(flowlaws::RouteDecl),
        Box::new(flowcalc::FlowThrough),
        Box::new(flowcalc::RouteConsistent),
        Box::new(inner::LayerDirection),
        Box::new(inner::ContextBoundary),
        Box::new(inner::ModelCodeName),
        Box::new(inner::CarriesType),
        Box::new(inner::GlossaryCodeName),
        Box::new(inner::AcTest),
        Box::new(VisualStale),
        Box::new(SignoffStale),
        Box::new(speclaws::SpecLiveChange),
        Box::new(speclaws::SpecBlur),
        Box::new(speclaws::ContractVersion),
        Box::new(external::ExternalSnapshot),
        Box::new(external::ExternalAclFields),
        Box::new(external::ExternalPublished),
        Box::new(external::ExternalRefresh),
        Box::new(statelaws::StateUndeclared),
        Box::new(statelaws::StateUnreachable),
        Box::new(statelaws::StateDeadEnd),
        Box::new(speclaws::DetailLaw { id: "DETAIL-REF" }),
        Box::new(speclaws::DetailLaw { id: "DETAIL-STALE" }),
        Box::new(speclaws::ThresholdChange),
    ]
}

/// 読み込みと形の検査の問題を指摘に変える法則（仕様の形の法則）。
struct ProblemLaw {
    id: &'static str,
    question: &'static str,
}

impl Law for ProblemLaw {
    fn id(&self) -> &str {
        self.id
    }

    fn check(&self, input: &Input) -> Result {
        let mut out = vec![];
        for p in input.problems {
            if p.law != self.id {
                continue;
            }
            out.push(Finding {
                law: self.id.into(),
                gap: report::GAP_SPEC.into(),
                severity: report::SEVERITY_ERROR.into(),
                degree: 1.0,
                strength: report::STRENGTH_VERIFIED.into(),
                message: p.message.clone(),
                question: self.question.into(),
                trace: vec![
                    Pos {
                        file: p.file.clone(),
                        line: p.line,
                    }
                    .to_string(),
                ],
                ..Default::default()
            });
        }
        Result {
            findings: out,
            ..Default::default()
        }
    }
}

/// 目視のファイルを確かめる（VISUAL-STALE）。
/// 形や出典の誤りはエラー。ハッシュ値が今のソースと違う（古い）目視は、判定に使わず、未観測として出す（安全とも違反とも扱わない）。
struct VisualStale;

impl Law for VisualStale {
    fn id(&self) -> &str {
        "VISUAL-STALE"
    }

    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let mut stale_by: BTreeMap<&str, usize> = BTreeMap::new();
        for e in input.visual {
            if e.status == visual::STATUS_INVALID {
                res.findings.push(Finding {
                    law: "VISUAL-STALE".into(),
                    gap: report::GAP_VISUAL.into(),
                    severity: report::SEVERITY_ERROR.into(),
                    degree: 1.0,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: format!("目視の形か出典が違います：{}", e.reason),
                    question:
                        "この目視を書き直しますか。出典のファイルが消えたなら、目視も削除しますか"
                            .into(),
                    trace: vec![format!("{}:{}", e.file, e.line)],
                    ..Default::default()
                });
            } else if e.status == visual::STATUS_STALE {
                *stale_by.entry(e.source.as_str()).or_default() += 1;
            }
        }
        // 出典の名前の順（BTreeMap の順）
        for (src, n) in stale_by {
            res.unobserved.push(Unobserved {
                what: format!("{src} の目視（{n} 件）"),
                reason: "目視が古い（目視の後に出典のファイルが変わった）。sdh visual plan で、目視をやり直す部分が分かる".into(),
            });
        }
        res
    }
}

/// 記録のある審査・承認が失効していないかを見る（SIGNOFF-STALE）。
/// 失効は警告にする。次の工程に進めるかどうかは、skill とフックが状態を見て止める。
struct SignoffStale;

impl Law for SignoffStale {
    fn id(&self) -> &str {
        "SIGNOFF-STALE"
    }

    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        for st in input.signoffs {
            if st.status != signoff::STALE || st.record.is_none() {
                continue;
            }
            let verb = match st.kind.as_str() {
                signoff::KIND_EXAMINATION => "examine",
                signoff::KIND_APPROVAL => "approve",
                _ => "",
            };
            res.findings.push(Finding {
                law: "SIGNOFF-STALE".into(),
                gap: report::GAP_SPEC.into(),
                severity: report::SEVERITY_WARNING.into(),
                degree: st.changed.len() as f64,
                strength: report::STRENGTH_VERIFIED.into(),
                message: format!(
                    "工程成果物 {} の{}が失効しています（{}）",
                    st.bundle,
                    signoff::kind_text(&st.kind),
                    st.reason
                ),
                question: format!(
                    "変わった内容を確認し直しますか（sdh {} {}）",
                    verb, st.bundle
                ),
                trace: vec![signoff::record_path(&st.kind, &st.bundle)],
                ..Default::default()
            });
        }
        res
    }
}

// ---- 法則の間で使う小さな道具 ----

/// 観測事実の値の、文字列の項目。
pub(crate) fn str_of<'a>(f: &'a Fact, key: &str) -> &'a str {
    f.str_value(key)
}

/// 観測事実のうち、目視のものがあれば visual。
pub(crate) fn strength_of(fs: &[&Fact]) -> String {
    for f in fs {
        if f.content.evidence.origin == crate::fact::ORIGIN_VISUAL {
            return report::STRENGTH_VISUAL.into();
        }
    }
    report::STRENGTH_VERIFIED.into()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::gojson::{self, ToJson};

    /// 適合テストの期待する結果のうち、仕様だけから決まる流れの法則の指摘・仮定と比べる。
    fn check_case(name: &str) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("conformance/testdata/cases")
            .join(name);
        let (s, problems) = crate::spec::load(&dir.join("input")).unwrap();
        let facts = crate::fact::from_spec(&s, "sdh-spec@test");
        let input = Input {
            spec: &s,
            base: None,
            facts: &facts,
            problems: &problems,
            tests_read: false,
            visual: &[],
            signoffs: &[],
        };
        let is_flow = |law: &str| law.starts_with("FLOW-") || law.starts_with("ROUTE-");
        let mut got_f = vec![];
        let mut got_a = vec![];
        for l in implemented() {
            if !is_flow(l.id()) {
                continue;
            }
            let r = l.check(&input);
            got_f.extend(r.findings.iter().map(|f| gojson::marshal(&f.to_json())));
            for a in r.assumptions {
                if !got_a.contains(&a) {
                    got_a.push(a);
                }
            }
        }
        let want =
            gojson::parse(&std::fs::read_to_string(dir.join("expected.json")).unwrap()).unwrap();
        let mut want_f: Vec<String> = want
            .get("findings")
            .and_then(|v| v.as_arr())
            .unwrap()
            .iter()
            .filter(|f| is_flow(f.get("law").and_then(|l| l.as_str()).unwrap()))
            .map(gojson::marshal)
            .collect();
        let mut want_a: Vec<String> = want
            .get("assumptions")
            .and_then(|v| v.as_arr())
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        got_f.sort();
        want_f.sort();
        got_a.sort();
        want_a.sort();
        assert_eq!(got_f, want_f, "{name} の指摘");
        assert_eq!(got_a, want_a, "{name} の仮定");
    }

    #[test]
    fn conformance_flow_cases() {
        for name in [
            "01-example-valid",
            "05-references",
            "06-flow-holds",
            "07-route-inconsistent",
            "08-matching",
            "09-not-computable",
        ] {
            check_case(name);
        }
    }

    #[test]
    fn builtin_covers_implemented() {
        for l in implemented() {
            assert!(BUILTIN.contains(&l.id()), "{}", l.id());
        }
    }
}

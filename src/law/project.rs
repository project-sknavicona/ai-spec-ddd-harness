//! 案件だけの法則（laws.yaml）と、手本コードの法則（POLESTAR-CLEAN）。

use std::collections::BTreeMap;

use super::{Input, Result, str_of, strength_of};
use crate::fact::{self, Fact};
use crate::report::{self, Finding};
use crate::spec::Spec;

/// laws.yaml の案件だけの法則を判定する（02 の「法則：laws.yaml」）。
/// selected は、走らせる法則の ID（検査範囲の laws の project/… から決まる）。
pub fn project_laws(input: &Input, selected: &dyn Fn(&str) -> bool) -> Result {
    let mut res = Result::default();
    let Some(laws) = &input.spec.laws else {
        return res;
    };
    let mut roles: BTreeMap<&str, &str> = BTreeMap::new();
    if let Some(cm) = &input.spec.context_map {
        for c in &cm.value.contexts {
            roles.insert(&c.name, &c.role);
        }
    }
    for l in &laws.value.laws {
        let Some(forbid) = &l.forbid else { continue };
        if !selected(&l.id) {
            continue;
        }
        let pos = match input.spec.id_pos.get(&l.id) {
            Some(p) => p.to_string(),
            None => laws.path.clone(),
        };
        let q = if l.question.is_empty() {
            format!(
                "「{}」に反してよい理由はありますか。あるなら、例外として ADR に残しますか",
                l.title
            )
        } else {
            l.question.clone()
        };
        let mut hits: Vec<&Fact> = vec![];
        for f in input.facts {
            if f.kind != forbid.kind || f.predicate != forbid.predicate {
                continue;
            }
            if !selects(&forbid.subject, side(f, true), &roles) {
                continue;
            }
            if !forbid.object.is_empty() && !selects_object(&forbid.object, f, &roles) {
                continue;
            }
            hits.push(f);
        }
        hits.sort_by(|a, b| a.content.evidence.source.cmp(&b.content.evidence.source)); // 安定な並べ替え
        for f in hits {
            let t = str_of(f, "target");
            let target = if t.is_empty() {
                String::new()
            } else {
                format!(" → {t}")
            };
            res.findings.push(Finding {
                law: l.id.clone(),
                gap: report::GAP_INNER.into(),
                severity: report::SEVERITY_ERROR.into(),
                degree: 1.0,
                strength: strength_of(&[f]),
                message: format!(
                    "{}「{}」に反しています：{}{}（{}）",
                    l.id,
                    l.title,
                    f.subject,
                    target,
                    origin_text(f)
                ),
                question: q.clone(),
                facts: vec![f.id.clone()],
                trace: vec![f.content.evidence.source.clone(), pos.clone()],
                ..Default::default()
            });
        }
    }
    res
}

struct Place<'a> {
    context: &'a str,
    layer: &'a str,
}

/// 観測事実の主語側（from）か目的語側（to）の、コンテキストと層を返す。
fn side(f: &Fact, from: bool) -> Place<'_> {
    if from {
        let mut c = str_of(f, "from_context");
        if c.is_empty() {
            c = str_of(f, "context");
        }
        let mut l = str_of(f, "from_layer");
        if l.is_empty() {
            l = str_of(f, "layer");
        }
        return Place {
            context: c,
            layer: l,
        };
    }
    Place {
        context: str_of(f, "to_context"),
        layer: str_of(f, "to_layer"),
    }
}

fn selects(sel: &BTreeMap<String, String>, p: Place, roles: &BTreeMap<&str, &str>) -> bool {
    if p.context.is_empty() {
        return false;
    }
    for (k, v) in sel {
        match k.as_str() {
            "context" => {
                if p.context != v {
                    return false;
                }
            }
            "role" => {
                if roles.get(p.context).copied().unwrap_or("") != v {
                    return false;
                }
            }
            "layer" => {
                if p.layer != v {
                    return false;
                }
            }
            _ => return false, // 語彙の誤りは SPEC-SCHEMA が出す
        }
    }
    true
}

/// 目的語側を選ぶ。target（行き先の名前。パターンの ** と * が使える。例：os/exec、net/**）は、
/// コンテキストに属さない行き先（標準ライブラリなど、imports_external の行き先）も選べる。
fn selects_object(sel: &BTreeMap<String, String>, f: &Fact, roles: &BTreeMap<&str, &str>) -> bool {
    let mut rest: BTreeMap<String, String> = BTreeMap::new();
    for (k, v) in sel {
        if k == "target" {
            if !crate::telescope::match_path(v, str_of(f, "target")) {
                return false;
            }
        } else {
            rest.insert(k.clone(), v.clone());
        }
    }
    rest.is_empty() || selects(&rest, side(f, false), roles)
}

fn origin_text(f: &Fact) -> &'static str {
    match f.content.evidence.origin.as_str() {
        fact::ORIGIN_SPEC => "仕様",
        fact::ORIGIN_TELESCOPE => "コード",
        _ => "目視",
    }
}

/// 手本コードのファイルに、部品内のずれの指摘が無いかを見る（POLESTAR-CLEAN）。
/// 他の法則の結果を読むので、ほかの法則の後に走らせる。
pub fn polestar_clean(s: &Spec, findings: &[Finding]) -> Vec<Finding> {
    let Some(ps_doc) = &s.polestars else {
        return vec![];
    };
    let mut out = vec![];
    for ps in &ps_doc.value.polestars {
        for f in findings {
            if f.gap != report::GAP_INNER {
                continue;
            }
            if !f.trace.iter().any(|t| split_pos(t).0 == ps.path) {
                continue;
            }
            out.push(Finding {
                law: "POLESTAR-CLEAN".into(),
                gap: report::GAP_INNER.into(),
                severity: report::SEVERITY_ERROR.into(),
                degree: 1.0,
                strength: f.strength.clone(),
                message: format!("手本コード（{}）の {} が {} に違反しています：{}", ps.pattern, ps.path, f.law, f.message),
                question: "このコードを手本として真似させてよいですか。手本コードを直しますか、それとも登録を解除しますか".into(),
                facts: f.facts.clone(),
                trace: f.trace.clone(),
                ..Default::default()
            });
        }
    }
    out
}

fn split_pos(t: &str) -> (&str, &str) {
    match t.rfind(':') {
        Some(i) => (&t[..i], &t[i + 1..]),
        None => (t, ""),
    }
}

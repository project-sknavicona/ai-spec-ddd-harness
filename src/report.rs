//! 判定の結果の形と、その出し方（03 の「報告」）。

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::gojson::{self, ToJson, Value};

pub const VERDICT_PASS: &str = "pass";
pub const VERDICT_BOUNDARY: &str = "pass_with_boundary";
pub const VERDICT_FAIL: &str = "fail";

pub const SEVERITY_ERROR: &str = "error";
pub const SEVERITY_WARNING: &str = "warning";

pub const STRENGTH_VERIFIED: &str = "verified";
pub const STRENGTH_ASSUMED: &str = "assumed";
pub const STRENGTH_VISUAL: &str = "visual";

pub const GAP_SPEC: &str = "spec";
pub const GAP_INNER: &str = "inner-gap";
pub const GAP_PATH: &str = "path-gap";
pub const GAP_ROUTE: &str = "route-gap";
/// 目視のファイルの誤り
pub const GAP_VISUAL: &str = "visual";

/// 判定の結果。
#[derive(Debug, Clone, Default)]
pub struct Result {
    pub verdict: String,
    pub field: FieldInfo,
    pub findings: Vec<Finding>,
    pub unobserved: Vec<Unobserved>,
    pub assumptions: Vec<String>,
    pub non_claims: Vec<String>,
    /// 基点と比べたとき（sdh check --base）だけ付く。
    pub comparison: Option<Comparison>,
}

/// 基点の結果との比較。
#[derive(Debug, Clone, Default)]
pub struct Comparison {
    pub base: String,
    pub resolved: Vec<Finding>,
    pub new: Vec<Finding>,
    pub continued: Vec<Finding>,
    pub interference: Vec<Interference>,
}

/// 干渉の候補：ある違反が解消し、同時に別の法則の違反が生じ、両者が同じ観測事実を根拠に含むもの。
#[derive(Debug, Clone, Default)]
pub struct Interference {
    pub resolved: String,
    pub new: String,
    pub shared_facts: Vec<String>,
}

/// 検査範囲の情報。
#[derive(Debug, Clone, Default)]
pub struct FieldInfo {
    pub examined: bool,
    pub approved: bool,
    pub digest: String,
    pub contexts: Vec<String>,
}

/// 指摘。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Finding {
    pub law: String,
    pub gap: String,
    pub severity: String,
    pub degree: f64,
    pub strength: String,
    pub message: String,
    pub question: String,
    /// 無ければ JSON に出さない。
    pub counterexample: Option<Value>,
    pub facts: Vec<String>,
    pub trace: Vec<String>,
    /// 警告を理由付きで受け容れたもの（sdh accept）。受容した警告は結果から消さず、受容済みとして出し続ける。
    pub accepted: bool,
    /// 受容の見直しの期限（YYYY-MM-DD）。期限のある受容に当たる警告だけに付く。無ければ JSON に出さない。
    pub accepted_until: String,
    /// 受容の見直しの期限を過ぎたもの。受容済みにせず、警告に戻す（accepted は false）。
    pub acceptance_expired: bool,
    /// 指摘に関わる設計判断（ADR）。選ばなかった案を添え、AI が同じ案を出し直さないようにする。無ければ JSON に出さない。
    pub decisions: Vec<DecisionRef>,
}

/// 指摘に関わる設計判断（spec/decisions/ADR-*.md の先頭の YAML）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DecisionRef {
    pub id: String,
    pub title: String,
    /// ADR の位置（file:line）
    pub at: String,
    pub rejected: Vec<Rejected>,
}

/// 選ばなかった案と、その理由。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rejected {
    pub option: String,
    pub reason: String,
}

/// 設計判断を 1 行で書く（人と AI が読む）。
pub fn decision_text(d: &DecisionRef) -> String {
    let mut b = format!("設計判断 {}「{}」（{}）", d.id, d.title, d.at);
    if !d.rejected.is_empty() {
        let xs: Vec<String> = d.rejected.iter().map(|r| format!("{}（{}）", r.option, r.reason)).collect();
        b.push_str(&format!("。選ばなかった案：{}", xs.join("／")));
    }
    b
}

pub fn decision_json(d: &DecisionRef) -> Value {
    Value::Obj(vec![
        ("id".into(), Value::str(&d.id)),
        ("title".into(), Value::str(&d.title)),
        ("at".into(), Value::str(&d.at)),
        (
            "rejected".into(),
            Value::Arr(
                d.rejected
                    .iter()
                    .map(|r| Value::Obj(vec![("option".into(), Value::str(&r.option)), ("reason".into(), Value::str(&r.reason))]))
                    .collect(),
            ),
        ),
    ])
}

/// 未観測の範囲。
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Unobserved {
    pub what: String,
    pub reason: String,
}

impl ToJson for Finding {
    fn to_json(&self) -> Value {
        let mut kv = vec![
            ("law".into(), Value::str(&self.law)),
            ("gap".into(), Value::str(&self.gap)),
            ("severity".into(), Value::str(&self.severity)),
            ("degree".into(), Value::Float(self.degree)),
            ("strength".into(), Value::str(&self.strength)),
            ("message".into(), Value::str(&self.message)),
            ("question".into(), Value::str(&self.question)),
        ];
        if let Some(c) = &self.counterexample {
            kv.push(("counterexample".into(), c.clone()));
        }
        kv.push(("facts".into(), Value::strs(&self.facts)));
        kv.push(("trace".into(), Value::strs(&self.trace)));
        if self.accepted {
            kv.push(("accepted".into(), Value::Bool(true)));
        }
        if !self.accepted_until.is_empty() {
            kv.push(("accepted_until".into(), Value::str(&self.accepted_until)));
        }
        if self.acceptance_expired {
            kv.push(("acceptance_expired".into(), Value::Bool(true)));
        }
        if !self.decisions.is_empty() {
            kv.push(("decisions".into(), Value::Arr(self.decisions.iter().map(decision_json).collect())));
        }
        Value::Obj(kv)
    }
}

impl ToJson for Unobserved {
    fn to_json(&self) -> Value {
        Value::Obj(vec![("what".into(), Value::str(&self.what)), ("reason".into(), Value::str(&self.reason))])
    }
}

impl ToJson for Interference {
    fn to_json(&self) -> Value {
        Value::Obj(vec![
            ("resolved".into(), Value::str(&self.resolved)),
            ("new".into(), Value::str(&self.new)),
            ("shared_facts".into(), Value::strs(&self.shared_facts)),
        ])
    }
}

impl ToJson for Comparison {
    fn to_json(&self) -> Value {
        Value::Obj(vec![
            ("base".into(), Value::str(&self.base)),
            ("resolved".into(), self.resolved.to_json()),
            ("new".into(), self.new.to_json()),
            ("continued".into(), self.continued.to_json()),
            ("interference".into(), self.interference.to_json()),
        ])
    }
}

impl ToJson for FieldInfo {
    fn to_json(&self) -> Value {
        Value::Obj(vec![
            ("examined".into(), Value::Bool(self.examined)),
            ("approved".into(), Value::Bool(self.approved)),
            ("digest".into(), Value::str(&self.digest)),
            ("contexts".into(), Value::strs(&self.contexts)),
        ])
    }
}

impl ToJson for Result {
    fn to_json(&self) -> Value {
        let mut kv = vec![
            ("verdict".into(), Value::str(&self.verdict)),
            ("field".into(), self.field.to_json()),
            ("findings".into(), self.findings.to_json()),
            ("unobserved".into(), self.unobserved.to_json()),
            ("assumptions".into(), Value::strs(&self.assumptions)),
            ("non_claims".into(), Value::strs(&self.non_claims)),
        ];
        if let Some(c) = &self.comparison {
            kv.push(("comparison".into(), c.to_json()));
        }
        Value::Obj(kv)
    }
}

impl Result {
    /// 並べ替えと合否の計算を行う。
    pub fn finalize(&mut self) {
        self.assumptions = unique(std::mem::take(&mut self.assumptions));
        self.unobserved = unique(std::mem::take(&mut self.unobserved));
        self.findings.sort_by(|a, b| {
            use std::cmp::Ordering;
            if a.severity != b.severity {
                return if a.severity == SEVERITY_ERROR { Ordering::Less } else { Ordering::Greater };
            }
            if a.law != b.law {
                return a.law.cmp(&b.law);
            }
            let (at, bt) = (a.trace.join(","), b.trace.join(","));
            if at != bt {
                return cmp_trace(&at, &bt);
            }
            a.message.cmp(&b.message)
        });
        self.verdict = verdict(self);
    }

    /// 指摘を入れ替えた後に、合否を計算し直す。
    pub fn recompute(&mut self) {
        self.verdict = verdict(self);
    }
}

fn unique<T: Clone + Ord>(xs: Vec<T>) -> Vec<T> {
    let mut seen = BTreeSet::new();
    xs.into_iter().filter(|x| seen.insert(x.clone())).collect()
}

/// "file:line" を、ファイル名、行の数値の順で比べる。
fn cmp_trace(a: &str, b: &str) -> std::cmp::Ordering {
    let (af, al) = split_trace(a);
    let (bf, bl) = split_trace(b);
    af.cmp(bf).then(al.cmp(&bl))
}

fn split_trace(t: &str) -> (&str, i64) {
    if let Some(i) = t.rfind(':') {
        // Go の Sscanf("%d") と同じく、先頭の数字だけを読む
        let rest = &t[i + 1..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '-' || *c == '+').collect();
        if let Ok(n) = digits.parse::<i64>() {
            return (&t[..i], n);
        }
    }
    (t, 0)
}

/// 03 の「合否の決め方」に従う。仮定がある（反例が見つからなかったのは試した範囲だけ、など）ときも、合格とは言わない。
fn verdict(r: &Result) -> String {
    let mut boundary = !r.unobserved.is_empty() || !r.assumptions.is_empty();
    for f in &r.findings {
        if f.severity == SEVERITY_ERROR {
            return VERDICT_FAIL.into();
        }
        if f.strength == STRENGTH_ASSUMED || f.strength == STRENGTH_VISUAL {
            boundary = true;
        }
    }
    if boundary { VERDICT_BOUNDARY.into() } else { VERDICT_PASS.into() }
}

/// JSON で出す（AI が読む）。
pub fn to_json(r: &Result) -> String {
    gojson::encode_indent(&r.to_json())
}

/// 人が読む形で出す。01 の P7 に従い、人が決めることだけを出す：
/// エラーと警告は問いと一緒に出し、未観測・仮定は件数だけを出す。詳細は JSON か sdh why で引く。
pub fn to_text(r: &Result) -> String {
    let mut b = String::new();
    let _ = writeln!(b, "結果: {}", verdict_text(&r.verdict));
    for f in &r.findings {
        let loc = f.trace.first().map(|t| format!("{t}  ")).unwrap_or_default();
        let _ = writeln!(b, "\n[{}] {} {}{}", finding_label(f), f.law, loc, f.message);
        if !f.question.is_empty() && !f.accepted {
            let _ = writeln!(b, "  問い: {}", f.question);
        }
        for d in &f.decisions {
            let _ = writeln!(b, "  {}", decision_text(d));
        }
    }
    if let Some(c) = &r.comparison {
        let _ = writeln!(b, "\n基点 {} と比較して：解消 {} 件、新規 {} 件、継続 {} 件", c.base, c.resolved.len(), c.new.len(), c.continued.len());
        for x in &c.interference {
            let _ = writeln!(b, "  干渉の候補：「{}」が解消し、「{}」が生じた（同じ観測事実 {}）", x.resolved, x.new, x.shared_facts.join("・"));
        }
    }
    if !r.unobserved.is_empty() || !r.assumptions.is_empty() {
        let _ = writeln!(b, "\n未観測 {} 件、仮定 {} 件（内容は --format json で見られます）", r.unobserved.len(), r.assumptions.len());
    }
    b
}

fn verdict_text(v: &str) -> &'static str {
    match v {
        VERDICT_PASS => "合格（pass）",
        VERDICT_BOUNDARY => "条件付きの合格（pass_with_boundary）",
        _ => "不合格（fail）",
    }
}

/// 指摘の種類の見出し。受容した警告は、見直しの期限があれば一緒に出す。期限を過ぎた受容は、警告に戻して出す。
fn finding_label(f: &Finding) -> String {
    if f.accepted {
        if f.accepted_until.is_empty() { "警告・受容済み".into() } else { format!("警告・受容済み（見直しの期限 {}）", f.accepted_until) }
    } else if f.severity == SEVERITY_ERROR {
        "エラー".into()
    } else if f.acceptance_expired {
        format!("警告・受容の期限切れ（見直しの期限 {}）", f.accepted_until)
    } else {
        "警告".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warning() -> Finding {
        Finding { law: "L".into(), severity: SEVERITY_WARNING.into(), message: "m".into(), question: "q？".into(), trace: vec!["spec/x.yaml:1".into()], ..Default::default() }
    }

    // 受容の期限は、あるときだけ出す。期限を過ぎた受容は警告に戻し、問いも出す。
    #[test]
    fn acceptance_until_in_output() {
        let plain = Finding { accepted: true, ..warning() };
        let live = Finding { accepted: true, accepted_until: "2027-03-31".into(), ..warning() };
        let dead = Finding { acceptance_expired: true, accepted_until: "2026-06-30".into(), ..warning() };

        let j = gojson::encode_indent(&plain.to_json());
        assert!(j.contains("\"accepted\": true") && !j.contains("accepted_until") && !j.contains("acceptance_expired"), "{j}");
        let j = gojson::encode_indent(&live.to_json());
        assert!(j.contains("\"accepted\": true") && j.contains("\"accepted_until\": \"2027-03-31\"") && !j.contains("acceptance_expired"), "{j}");
        let j = gojson::encode_indent(&dead.to_json());
        assert!(!j.contains("\"accepted\"") && j.contains("\"accepted_until\": \"2026-06-30\"") && j.contains("\"acceptance_expired\": true"), "{j}");

        let mut r = Result { findings: vec![plain, live, dead], ..Default::default() };
        r.finalize();
        let t = to_text(&r);
        assert!(t.contains("[警告・受容済み] L"), "{t}");
        assert!(t.contains("[警告・受容済み（見直しの期限 2027-03-31）] L"), "{t}");
        assert!(t.contains("[警告・受容の期限切れ（見直しの期限 2026-06-30）] L"), "{t}");
        assert_eq!(t.matches("問い: q？").count(), 1, "{t}");
    }
}

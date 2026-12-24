//! 設計判断（ADR）と、指摘・約束（sdh contract）を結ぶ（02 の「decisions/ADR-*.md」）。
//!
//! ADR の先頭の YAML の relates_to に書いたものを、2 つに分けて使う。
//!   - 法則の ID（組み込みの法則と laws.yaml の法則）
//!   - それ以外（仕様の要素の ID・名前、コンテキストの名前）
//!
//! 両方を書いた ADR は、法則も要素も当てはまるときだけ結ぶ。片方だけなら、その片方が当てはまれば結ぶ。
//! 例：[CONTEXT-BOUNDARY, ordering] は、ordering が関わる CONTEXT-BOUNDARY の指摘だけに付く。

use std::collections::{BTreeMap, BTreeSet};

use crate::fact::Fact;
use crate::law::{self, str_of};
use crate::report::{DecisionRef, Finding, Rejected};
use crate::spec::{Decision, Doc, Spec};

/// relates_to を、法則の ID とそれ以外に分ける。
fn split<'a>(s: &Spec, d: &'a Decision) -> (Vec<&'a str>, Vec<&'a str>) {
    let project: BTreeSet<&str> = s.laws.as_ref().map(|l| l.value.laws.iter().map(|x| x.id.as_str()).collect()).unwrap_or_default();
    d.relates_to.iter().map(String::as_str).partition(|r| law::BUILTIN.contains(r) || project.contains(r))
}

/// ADR が、法則の集まり laws と、要素の集まり elements に関わるか。
pub fn relates(s: &Spec, d: &Decision, laws: &BTreeSet<String>, elements: &BTreeSet<String>) -> bool {
    let (ls, es) = split(s, d);
    if ls.is_empty() && es.is_empty() {
        return false;
    }
    (ls.is_empty() || ls.iter().any(|l| laws.contains(*l))) && (es.is_empty() || es.iter().any(|e| elements.contains(*e)))
}

/// 指摘や約束に添える形にする。
pub fn to_ref(s: &Spec, d: &Doc<Decision>) -> DecisionRef {
    let at = s.id_pos.get(&d.value.id).map(|p| p.to_string()).unwrap_or_else(|| d.path.clone());
    DecisionRef {
        id: d.value.id.clone(),
        title: d.value.title.clone(),
        at,
        rejected: d.value.rejected.iter().map(|r| Rejected { option: r.option.clone(), reason: r.reason.clone() }).collect(),
    }
}

/// 指摘ごとに、関わる ADR を添える。
/// 指摘の要素は、根拠の観測事実のコンテキストと、位置（trace）にある仕様の要素の ID・名前。
pub fn link(s: &Spec, facts: &[Fact], findings: &mut [Finding]) {
    if s.decisions.is_empty() {
        return;
    }
    let by_id: BTreeMap<&str, &Fact> = facts.iter().map(|f| (f.id.as_str(), f)).collect();
    // 位置（file:line）→ そこにある要素の ID・名前
    let mut at_pos: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (id, p) in &s.id_pos {
        at_pos.entry(p.to_string()).or_default().push(id.clone());
    }
    for (key, p) in &s.name_pos {
        // 「種類:名前」と「種類:名前@ファイル」（同じ名前がほかのファイルにもあるとき、それぞれの位置）
        if let Some((_, name)) = key.split_once(':') {
            let name = name.split_once('@').map_or(name, |(n, _)| n);
            at_pos.entry(p.to_string()).or_default().push(name.to_string());
        }
    }
    for f in findings.iter_mut() {
        let laws: BTreeSet<String> = [f.law.clone()].into_iter().collect();
        let mut elements: BTreeSet<String> = BTreeSet::new();
        for id in &f.facts {
            if let Some(x) = by_id.get(id.as_str()) {
                for k in ["context", "from_context", "to_context"] {
                    let c = str_of(x, k);
                    if !c.is_empty() {
                        elements.insert(c.to_string());
                    }
                }
            }
        }
        for t in &f.trace {
            if let Some(xs) = at_pos.get(t) {
                elements.extend(xs.iter().cloned());
            }
        }
        f.decisions = s.decisions.iter().filter(|d| relates(s, &d.value, &laws, &elements)).map(|d| to_ref(s, d)).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec_with(relates_to: &[&str]) -> Spec {
        let dir = std::env::temp_dir().join(format!("sdh-decision-{}-{}", std::process::id(), relates_to.join("_")));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("spec/decisions")).unwrap();
        let rel = relates_to.join(", ");
        std::fs::write(
            dir.join("spec/decisions/ADR-0001.md"),
            format!("---\nformat: sdh/decision@1\nid: ADR-0001\ntitle: 直接呼ぶ\nrelates_to: [{rel}]\nrejected:\n  - option: 腐敗防止層\n    reason: 遅い\n---\n# ADR-0001\n"),
        )
        .unwrap();
        let (s, _) = crate::spec::load(&dir).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        s
    }

    fn set(xs: &[&str]) -> BTreeSet<String> {
        xs.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn relates_by_law_and_element() {
        let s = spec_with(&["CONTEXT-BOUNDARY", "ordering"]);
        let d = &s.decisions[0].value;
        assert_eq!(d.rejected.len(), 1);
        assert_eq!(s.id_pos["ADR-0001"].to_string(), "spec/decisions/ADR-0001.md:3", "行番号はファイルの行番号に一致させます");
        assert!(relates(&s, d, &set(&["CONTEXT-BOUNDARY"]), &set(&["ordering", "payment"])));
        assert!(!relates(&s, d, &set(&["CONTEXT-BOUNDARY"]), &set(&["payment"])), "要素が当てはまらなければ結びません");
        assert!(!relates(&s, d, &set(&["LAYER-DIRECTION"]), &set(&["ordering"])), "法則が当てはまらなければ結びません");
        let only_law = spec_with(&["LAYER-DIRECTION"]);
        assert!(relates(&only_law, &only_law.decisions[0].value, &set(&["LAYER-DIRECTION"]), &set(&[])));
        let none = spec_with(&[]);
        assert!(!relates(&none, &none.decisions[0].value, &set(&["LAYER-DIRECTION"]), &set(&["x"])), "何も書いていない ADR は結びません");
    }

    #[test]
    fn markdown_without_front_matter_is_skipped() {
        assert_eq!(crate::spec::front_matter("# ADR\n---\na: 1\n---\n"), None);
        assert_eq!(crate::spec::front_matter("---\r\na: 1\r\n---\r\nbody"), Some("a: 1".into()));
        assert_eq!(crate::spec::front_matter("---\na: 1\n"), None, "閉じていなければ読みません");
    }
}

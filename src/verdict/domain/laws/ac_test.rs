//! AC-TEST：受入基準ごとに、その ID を持つテストがあるか。手順書だけのテストなどの例外は認めない。

use std::collections::{BTreeMap, BTreeSet};

use crate::observation::domain::fact::{Fact, FactKind};
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::bundle::Stage;
use crate::specification::domain::feature::Feature;
use crate::verdict::domain::finding::{Finding, Gap, Severity};
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// 仕様に書いた受入基準の ID。テストは番号の部分だけを書くので、番号で照合する（TR-0003-MATCH-NUMBER）。
type AcceptanceId = crate::specification::domain::identifier::AcceptanceId;

const LAW: &str = "AC-TEST";

pub fn check(input: &JudgeInput) -> LawOutcome {
    let features = &input.spec.features;
    let mut out = LawOutcome::default();
    if !input.observed.tests_read {
        if !features.is_empty() {
            let reason = "テストを読むコード解析が検査範囲に無い（読めるのは Go・Java・TypeScript・Python・Rust のテスト）";
            out.unobserved.push(Unobserved::new(format!("受入基準とテストの結び付き（{LAW}）"), reason));
        }
        return out;
    }
    let tests = first_tests(&input.observed.facts);
    let ids: Vec<(&str, &Feature, AcceptanceId)> =
        features.iter().flat_map(|f| f.value.acceptance.iter().map(|a| (f.path.as_str(), &f.value, AcceptanceId::new(&a.id)))).collect();
    for (path, feature, id) in ids.iter().filter(|(_, _, id)| !tests.contains_key(id.number())) {
        let Some((severity, state)) = weight(feature, input.is_confirmed(Stage::Feature)) else { continue };
        let message = format!("受入基準 {id} を確認するテストがありません（{} は{state}）", feature.id);
        let question = format!("{id} を自動のテストで確認できますか。確認できないなら、確認できる形に受入基準を書き直せますか");
        let finding = Finding::new(LAW, severity, message, question).at([input.spec.position_of_id(id.as_str(), path)]);
        out.findings.push(Finding { gap: Gap::Inner, ..finding });
    }
    let untested = out.findings.len();
    if untested > 0 && tests.is_empty() {
        out.findings.push(no_id_was_read(untested));
    }
    let known: BTreeSet<&str> = ids.iter().map(|(_, _, id)| id.number()).collect();
    for (number, test) in tests.iter().filter(|(number, _)| !known.contains(*number)) {
        let message = format!("テスト {} が、仕様に無い受入基準 {number} を指しています", test.text("test"));
        let question = format!("{number} は消えたか、番号が変わりましたか。テストの ID を直しますか");
        out.findings.push(Finding::warning(LAW, message, question).based_on(test));
    }
    out
}

/// テストが指す受入基準の番号ごとの、最初のテスト。番号の順。
fn first_tests(facts: &[Fact]) -> BTreeMap<&str, &Fact> {
    let mut tests = BTreeMap::new();
    for fact in facts.iter().filter(|f| f.kind() == FactKind::Trace && f.predicate() == "tested_by") {
        tests.entry(fact.subject()).or_insert(fact);
    }
    tests
}

/// テストが無いときの重大さと、機能仕様の状態の説明。書いている途中の機能仕様は指摘しないので None。
/// 機能仕様はまとめて確認するので、確認が有効なら、どの機能仕様も承認済みである。
fn weight(feature: &Feature, is_approved: bool) -> Option<(Severity, &'static str)> {
    if feature.status == "live" {
        Some((Severity::Error, "本番で動いている"))
    } else {
        is_approved.then_some((Severity::Warning, "承認済み"))
    }
}

/// ID を書いたテストが 1 つも無いことの指摘。受入基準ごとの指摘だけでは、原因が検査範囲の設定にあると分からない。
fn no_id_was_read(untested: usize) -> Finding {
    let message = "テストから受入基準の ID を 1 つも読めていません。テストのファイルが検査範囲（code.include）の外にあるか、除かれている（code.exclude）か、テストに ID を書いていません";
    let question = "テストのファイルを検査範囲に入れますか。テストに受入基準の ID を書きますか";
    Finding { gap: Gap::Inner, degree: untested as f64, ..Finding::warning(LAW, message.into(), question).at(["spec/field.yaml"]) }
}

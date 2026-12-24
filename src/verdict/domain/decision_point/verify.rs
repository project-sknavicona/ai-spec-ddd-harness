//! 実装と検証の要判断事項：受領証と AI レビューに残ったもの（V1〜V10）。

use std::sync::LazyLock;

use regex::Regex;

use super::DecisionKind::{Choice, Unobserved};
use super::{DecisionItem, DecisionPoint};
use crate::attestation::domain::acceptance_id::AcceptanceId;
use crate::attestation::domain::current_receipt::CurrentReceipt;
use crate::attestation::domain::lint::LintFinding;
use crate::attestation::domain::outcome::AcceptanceResult;
use crate::attestation::domain::receipt::Receipt;
use crate::attestation::domain::test_link::links_from_facts;
use crate::observation::domain::fact::Fact;
use crate::specification::domain::bundle::Stage;
use crate::specification::domain::record_place::{RECEIPTS_DIR, REVIEWS_DIR};
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::confirmed::{LeftFinding, LeftFindingAnswer};

/// 静的解析の指摘を、何件まで一覧に出すか。
const MOST_LINT_FINDINGS: usize = 30;
/// 指摘の文の語で要求を探すときの、語の最短の長さ。
const SHORTEST_WORD: usize = 6;

static READ_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[\s;|&(])cat\s+([^\s;|&)]+)").expect("cat の正規表現は正しい"));
/// パスや名前のような、区切りの入った英字の語。
static PATH_LIKE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9_.]+[-/][A-Za-z0-9_./-]+").expect("語の正規表現は正しい"));

/// 実装と検証の問いを求めるのに使う値。
#[derive(Debug, Clone, Copy)]
pub struct VerifySources<'a> {
    pub spec: &'a Spec,
    /// 受領証に結び付きが書いてないときに、今のテストのコードから補うために使う
    pub facts: &'a [Fact],
    /// 受領証の状態。調べていなければ None
    pub receipt: Option<&'a CurrentReceipt>,
    /// すべての工程成果物の、AI レビューで残した指摘
    pub left_findings: &'a [LeftFinding],
}

pub fn verify_points(sources: &VerifySources) -> Vec<DecisionPoint> {
    let spec = sources.spec;
    let acceptance: Vec<AcceptanceId> = spec.features.iter().flat_map(|f| &f.value.acceptance).map(|a| AcceptanceId::new(&a.id)).collect();
    let mut points = vec![];
    match sources.receipt.and_then(CurrentReceipt::found) {
        None => points.push(no_receipt(sources.receipt)),
        Some(found) => {
            let receipt = &found.receipt;
            points.extend(made_with_changes(receipt, &found.commit));
            points.extend(not_passed(receipt, &acceptance));
            points.extend(read_results(receipt));
            points.extend(without_evidence(receipt, &acceptance, sources.facts));
            points.extend(no_coverage(receipt));
            points.extend(lint(receipt));
        }
    }
    points.extend(sources.receipt.and_then(uncommitted));
    points.extend(left_findings(spec, sources.left_findings));
    points
}

fn receipt_point(rule: &str, title: String, advice: &str) -> DecisionPoint {
    DecisionPoint::new(rule, "verify-receipt", Unobserved, RECEIPTS_DIR, title, advice)
}

/// V1：受領証が無い。
fn no_receipt(state: Option<&CurrentReceipt>) -> DecisionPoint {
    let reason = state.and_then(CurrentReceipt::missing).map_or(String::new(), |reason| reason.to_string());
    let title = "テストの受領証がありません。テストが通ったかを確認できません。".to_string();
    receipt_point("V1", title, "sdh attest でテストを実行して受領証を作り、コミットする。").evidence("理由", reason)
}

/// V2：コミットしていない変更がある状態で作った受領証。
fn made_with_changes(receipt: &Receipt, commit: &str) -> Option<DecisionPoint> {
    let title = "受領証は、コミットしていない変更がある状態で作られています。どのコードでテストしたかが定まりません。".to_string();
    let point = || receipt_point("V2", title, "コミットしてから、sdh attest をやり直す。").evidence("受領証のコミット", commit);
    receipt.dirty.then(point)
}

/// V3：合格していない受入基準。
fn not_passed(receipt: &Receipt, acceptance: &[AcceptanceId]) -> Option<DecisionPoint> {
    let label = |id| match receipt.results.get(id) {
        Some(AcceptanceResult::Pass) => None,
        Some(AcceptanceResult::Fail) => Some("不合格"),
        Some(AcceptanceResult::NotRun) => Some("未実行"),
        Some(AcceptanceResult::Other(name)) if name == "skip" => Some("飛ばした"),
        Some(AcceptanceResult::Other(_)) | None => Some("結果なし"),
    };
    let items: Vec<DecisionItem> = acceptance.iter().filter_map(|id| Some(DecisionItem::new(id.as_str(), label(id)?))).collect();
    if items.is_empty() {
        return None;
    }
    let title = format!("合格していない受入基準が {} 件あります。", items.len());
    let advice = "不合格・未実行のものは、直してから sdh attest をやり直す。結果の無いものは、テストの名前に受入基準の番号が入っているかを確認する。";
    Some(DecisionPoint::new("V3", "verify-notpass", Unobserved, RECEIPTS_DIR, title, advice).items(items))
}

/// V6：テストのコマンドが、ほかで作った結果のファイルを読んでいる。
fn read_results(receipt: &Receipt) -> Option<DecisionPoint> {
    let command = receipt.command.join(" ");
    let items: Vec<DecisionItem> = READ_FILE.captures_iter(&command).map(|file| DecisionItem::new(&file[1], "")).collect();
    if items.is_empty() {
        return None;
    }
    let title = format!("テストのコマンドが、ほかで作ったテストの結果のファイルを {} 件読んでいます。その結果は、どこで作られたものか確認しましたか。", items.len());
    let advice = "受領証には、どの受入基準の結果が読んだファイルから来たかの区別が無い（合否の数には、両方が混ざる）。読んだファイルが、どのコミットで、どこで（ローカル・CI など）テストを動かした結果かを、書いた人に聞く。CI で sdh recheck（受領証のテストの一部を動かし直して照らす）が通っているかは、PR の CI の結果で見る（このページには出ない）。";
    Some(receipt_point("V6", title, advice).items(items))
}

/// V10：合格したが、確認した実際の値の記録が無い受入基準。
fn without_evidence(receipt: &Receipt, acceptance: &[AcceptanceId], facts: &[Fact]) -> Option<DecisionPoint> {
    let mut receipt = receipt.clone();
    // 0.9.14 までの受領証には、受入基準とテストの結び付きが無いので補う
    receipt.fill_links(acceptance, &links_from_facts(facts, acceptance));
    let passed = acceptance.iter().filter(|id| receipt.results.get(id) == Some(&AcceptanceResult::Pass));
    let unrecorded = passed.filter(|id| !receipt.has_evidence(id));
    let items: Vec<DecisionItem> = unrecorded.map(|id| DecisionItem::new(id.as_str(), "合格（実際の値の記録なし）")).collect();
    if items.is_empty() {
        return None;
    }
    let title = format!("合格した受入基準のうち {} 件は、テストが確認した実際の値を記録していません。何を確認して合格としたかを辿れません。", items.len());
    let advice = "テストの中で、確認した実際の値を出力してから、sdh attest をやり直す（Go は t.Logf、Rust は println! と cargo test -- --show-output、JUnit の XML なら標準出力）。";
    Some(receipt_point("V10", title, advice).items(items))
}

/// V7：カバレッジの記録が無い。
fn no_coverage(receipt: &Receipt) -> Option<DecisionPoint> {
    let title = "カバレッジを記録していません。テストでコードのどこが実行されたかが分かりません。".to_string();
    let advice = "sdh attest に --coverage でカバレッジのファイル（Go の coverprofile・LCOV・Cobertura・JaCoCo）を渡して、テストをやり直す。";
    receipt.coverage.is_none().then(|| receipt_point("V7", title, advice))
}

/// V8：静的解析の記録が無い。V9：静的解析の指摘が残っている。
fn lint(receipt: &Receipt) -> Option<DecisionPoint> {
    let Some(lint) = &receipt.lint else {
        let title = "静的解析を記録していません。コードを読めば分かる誤りを、誰も確認していません。".to_string();
        let advice = "静的解析（go vet・golangci-lint・cargo clippy・ESLint など）の結果のファイルを、sdh attest に --lint で渡して、テストをやり直す。";
        return Some(receipt_point("V8", title, advice));
    };
    let of_level = |level: &str| lint.findings.iter().filter(|f| f.level == level).count();
    let (errors, warnings) = (of_level("error"), of_level("warning"));
    if errors + warnings == 0 {
        return None;
    }
    let title = format!("静的解析の指摘が {} 件あります（error {errors}・warning {warnings}）。直さないままでよいですか。", errors + warnings);
    let advice = "指摘ごとに、直すか、直さない理由（誤検出など）を書いた人に聞く。";
    let item = |f: &LintFinding| DecisionItem::new(format!("{}:{}　{}", f.file, f.line, f.rule), format!("{}（{}・{}）", f.message, f.level, f.tool));
    let shown = lint.findings.iter().filter(|f| matches!(f.level.as_str(), "error" | "warning")).take(MOST_LINT_FINDINGS);
    Some(DecisionPoint::new("V9", "verify-receipt", Choice, RECEIPTS_DIR, title, advice).items(shown.map(item).collect()))
}

/// V5：コミットしていない変更がある。
fn uncommitted(state: &CurrentReceipt) -> Option<DecisionPoint> {
    let files = &state.uncommitted;
    if files.is_empty() {
        return None;
    }
    let title = format!("コミットしていない変更があるファイルが {} 件あります。受領証の合否は、今のコードのものとは限りません。", files.len());
    let advice = "変更をコミットしてから sdh attest をやり直すか、変更を元に戻す。";
    let point = DecisionPoint::new("V5", "verify-receipt", Unobserved, "git status", title, advice);
    Some(point.items(files.iter().map(|file| DecisionItem::new(file, "")).collect()))
}

/// V4：AI レビューで、直さずに残した指摘。
fn left_findings(spec: &Spec, all: &[LeftFinding]) -> Option<DecisionPoint> {
    let left: Vec<&LeftFinding> = all.iter().filter(|f| f.bundle.stage() == Stage::Verify).collect();
    let source = format!("{REVIEWS_DIR}/{}.yaml", left.first()?.bundle);
    let title = format!("AI レビューの指摘のうち、直さずに残したものが {} 件あります。直さないままでよいですか。", left.len());
    let advice = "直さない理由が、利用者に見える振る舞いや仕様との食い違いを残さないかを確認する。";
    let point = DecisionPoint::new("V4", "verify-review", Choice, &source, title, advice);
    Some(point.items(left.into_iter().map(|finding| left_finding_item(spec, finding)).collect()))
}

/// 残した指摘。仕様の文との食い違いに気づけるように、指摘の語を含む要求も書く。
fn left_finding_item(spec: &Spec, finding: &LeftFinding) -> DecisionItem {
    let text = format!("{}：{}", finding.reviewer, finding.summary);
    let mut note = match &finding.answer {
        LeftFindingAnswer::Open => "まだ対処していない",
        LeftFindingAnswer::Declined => "意図どおりなので直さない",
        LeftFindingAnswer::FalsePositive => "指摘の誤り",
        LeftFindingAnswer::Other(written) => written,
    }
    .to_string();
    if !finding.reason.is_empty() {
        note.push_str(&format!("（{}）", finding.reason));
    }
    let words: Vec<&str> = PATH_LIKE.find_iter(&text).map(|word| word.as_str()).filter(|word| word.len() >= SHORTEST_WORD).collect();
    let requirements = spec.features.iter().flat_map(|f| f.value.requirements.iter().map(|r| (&f.value.id, r)));
    let related = requirements.filter(|(_, r)| words.iter().any(|word| r.ears.contains(word)));
    let related: Vec<String> = related.map(|(feature, r)| format!("{}（{feature}）", r.id)).collect();
    if !related.is_empty() {
        note.push_str(&format!("\n指摘の語を含む要求：{}", related.join("、")));
    }
    DecisionItem::new(text, note)
}

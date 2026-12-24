//! 品質の指標の全文：合格の根拠の有無、カバレッジ、静的解析の指摘。

use std::collections::BTreeMap;

use super::tested::receipt_caution;
use crate::attestation::domain::acceptance_id::AcceptanceId;
use crate::attestation::domain::coverage::{Coverage, Covered};
use crate::attestation::domain::lint::Lint;
use crate::attestation::domain::receipt::Receipt;
use crate::foundation::domain::path::match_path;
use crate::showcase::domain::materials::Materials;
use crate::showcase::presentation::explain::escape::{code, esc};
use crate::showcase::presentation::explain::writer::PageWriter;
use crate::verdict::domain::decision_point::wording::context_label;

/// ファイルが属するコンテキスト。割り当てが無ければ空。
fn context_of_file(given: &Materials, file: &str) -> String {
    let code = given.spec.field.as_ref().and_then(|d| d.value.code.as_ref());
    let owner = code.and_then(|code| code.contexts.iter().find(|m| match_path(&m.r#match, file)));
    owner.map(|m| m.context.clone()).unwrap_or_default()
}

/// 表に出すコンテキストの名前。割り当てが無ければ「―」。
fn context_cell(given: &Materials, file: &str) -> String {
    match context_of_file(given, file).as_str() {
        "" => "―".into(),
        context => esc(&context_label(&given.spec, context)),
    }
}

/// 合格の根拠（テストが出力した実際の値）がある受入基準の数と、受入基準の数。
pub fn evidence_count(given: &Materials, receipt: &Receipt) -> (usize, usize) {
    let acceptances = given.acceptances();
    let with = acceptances.iter().filter(|(_, id)| receipt.has_evidence(&AcceptanceId::new(id))).count();
    (with, acceptances.len())
}

/// 実行された割合（％）。
pub fn percent(covered: Covered) -> f64 {
    if covered.total == 0 { 0.0 } else { covered.hit as f64 * 100.0 / covered.total as f64 }
}

/// 数える単位の名前。
pub fn coverage_unit(coverage: &Coverage) -> &'static str {
    if coverage.unit == "statements" { "文" } else { "行" }
}

/// カバレッジを、コンテキストごとに合わせる。割り当ての無いファイルは、空の名前に入れる。
pub fn coverage_by_context(given: &Materials, coverage: &Coverage) -> BTreeMap<String, Covered> {
    let mut contexts: BTreeMap<String, Covered> = BTreeMap::new();
    for (file, covered) in &coverage.files {
        let sum = contexts.entry(context_of_file(given, file)).or_default();
        sum.hit += covered.hit;
        sum.total += covered.total;
    }
    contexts
}

/// 静的解析の指摘の、重大度ごとの数。
pub fn lint_counts(lint: &Lint) -> String {
    let count = |level: &str| lint.findings.iter().filter(|finding| finding.level == level).count();
    format!("error {}・warning {}・note {}", count("error"), count("warning"), count("note"))
}

/// 品質の指標のページの本文。
pub fn quality(page: &mut PageWriter, given: &Materials) {
    let Some(verified) = page.verified else { return no_receipt(page) };
    let Some(receipt) = verified.shown_receipt() else { return no_receipt(page) };
    page.push(&receipt_caution(verified));
    page.h2("q-evidence", "合格の根拠（テストが記録した実際の値）");
    let (with, all) = evidence_count(given, receipt);
    page.push(&format!(
        "<p>受入基準 {all} 件のうち、テストが確認した実際の値を出力し、受領証に残っているものは <b>{with} 件</b>です。{}</p>",
        if with < all { "残りは、合格・不合格の結果だけで、何を確認して合格としたかを辿れません。" } else { "" }
    ));
    page.h2("q-coverage", "カバレッジ（テストで実行されたコードの割合）");
    match &receipt.coverage {
        None => page.push("<p class=\"whymiss\">カバレッジを記録していません。sdh attest に --coverage でカバレッジのファイルを渡すと、ここに出ます。</p>"),
        Some(coverage) => coverage_tables(page, given, coverage),
    }
    page.h2("q-lint", "静的解析（コードを動かさずに読んで見つけた問題）");
    match &receipt.lint {
        None => page.push("<p class=\"whymiss\">静的解析を記録していません。sdh attest に --lint で静的解析の結果のファイルを渡すと、ここに出ます。</p>"),
        Some(lint) => lint_table(page, given, lint),
    }
}

fn no_receipt(page: &mut PageWriter) {
    page.push("<p class=\"whymiss\">テストの受領証がありません（sdh attest）。</p>");
}

fn coverage_tables(page: &mut PageWriter, given: &Materials, coverage: &Coverage) {
    let total = coverage.total();
    page.push(&format!("<p>全体：<b>{:.1}%</b>（{} / {} {}。読んだ形 {}）</p>", percent(total), total.hit, total.total, coverage_unit(coverage), esc(&coverage.format)));
    let shares = |covered: Covered| [format!("{:.1}%", percent(covered)), format!("{} / {}", covered.hit, covered.total)];

    page.h3("q-coverage-ctx", "コンテキストごと");
    page.table_head(&["コンテキスト", "割合", "実行された数 / 全体"]);
    for (context, covered) in coverage_by_context(given, coverage) {
        let (id, name) = match context.as_str() {
            "" => ("none", "（どのコンテキストにも割り当てていないファイル）".to_string()),
            context => (context, context_label(&given.spec, context)),
        };
        let [share, count] = shares(covered);
        page.tr(&format!("q-cov-{id}"), &format!("カバレッジ {name}"), &[esc(&name), share, count]);
    }
    page.table_end();

    page.h3("q-coverage-files", "ファイルごと（割合の低い順）");
    page.table_head(&["ファイル", "コンテキスト", "割合", "実行された数 / 全体"]);
    let mut files: Vec<(&String, Covered)> = coverage.files.iter().map(|(file, covered)| (file, *covered)).collect();
    files.sort_by(|a, b| percent(a.1).total_cmp(&percent(b.1)).then(a.0.cmp(b.0)));
    for (i, (file, covered)) in files.into_iter().enumerate() {
        let [share, count] = shares(covered);
        page.tr(&format!("q-file-{}", i + 1), &format!("カバレッジ {file}"), &[code(file), context_cell(given, file), share, count]);
    }
    page.table_end();
}

fn lint_table(page: &mut PageWriter, given: &Materials, lint: &Lint) {
    page.push(&format!("<p>実行したツール：{}。指摘 <b>{} 件</b>（{}）。</p>", esc(&lint.tools.join("・")), lint.findings.len(), lint_counts(lint)));
    if lint.findings.is_empty() {
        return;
    }
    page.table_head(&["重大度", "場所", "コンテキスト", "規則", "指摘"]);
    let order = |level: &str| ["error", "warning"].iter().position(|known| *known == level).unwrap_or(2);
    let mut findings: Vec<_> = lint.findings.iter().collect();
    findings.sort_by_key(|finding| (order(&finding.level), &finding.file, finding.line));
    for (i, finding) in findings.into_iter().enumerate() {
        let n = i + 1;
        let cells = [
            esc(&finding.level),
            code(&format!("{}:{}", finding.file, finding.line)),
            context_cell(given, &finding.file),
            format!("{} <span class=\"dim\">{}</span>", code(&finding.rule), esc(&finding.tool)),
            esc(&finding.message),
        ];
        page.tr(&format!("q-lint-{n}"), &format!("静的解析の指摘 {n}"), &cells);
    }
    page.table_end();
}

//! テストの合否と、品質の指標の図。

use super::still_figure;
use crate::attestation::domain::receipt::Receipt;
use crate::showcase::domain::materials::{Materials, StageMaterial, result_of};
use crate::showcase::presentation::explain::context_view::{context_color, context_title};
use crate::showcase::presentation::explain::detail::quality::{coverage_by_context, coverage_unit, evidence_count, lint_counts, percent};
use crate::showcase::presentation::explain::escape::esc;
use crate::showcase::presentation::explain::parts::{QUALITY, detail_href};

/// 合格・不合格・未実行・結果なしの数。
pub struct ResultCounts {
    pub all: usize,
    pub passed: usize,
    pub failed: usize,
    pub not_run: usize,
    pub unknown: usize,
}

/// 仕様の受入基準を、受領証の結果で数える。
pub fn count_results(given: &Materials, receipt: &Receipt) -> ResultCounts {
    let results: Vec<Option<&str>> = given.acceptances().iter().map(|(_, id)| result_of(receipt, id)).collect();
    let count = |name: &str| results.iter().filter(|result| **result == Some(name)).count();
    let (passed, failed, not_run) = (count("pass"), count("fail"), count("not_run"));
    ResultCounts { all: results.len(), passed, failed, not_run, unknown: results.len() - passed - failed - not_run }
}

/// 合否の棒。実装と検証のほかでは空。
pub fn result_meter(given: &Materials, stage: &StageMaterial) -> String {
    let Some(verified) = &stage.verified else { return String::new() };
    let Some(receipt) = &verified.receipt else {
        return still_figure("<div class=\"meter none\"><b>受領証がありません</b></div>", "テストの受領証（sdh attest）がまだ無いので、合否を出せません。");
    };
    let ResultCounts { all, passed, failed, not_run, unknown } = count_results(given, receipt);
    let part = |class: &str, count: usize| format!("<span class=\"{class}\" style=\"width:{:.2}%\"></span>", count as f64 * 100.0 / all.max(1) as f64);
    let meter = format!(
        "<div class=\"meter ianim\"><div class=\"mbig\"><b data-count=\"{passed}\">{passed}</b> / {all} 件 合格</div><div class=\"mbar\" role=\"img\" aria-label=\"合格 {passed}・不合格 {failed}・未実行 {not_run}・結果なし {unknown}\">{}{}{}{}</div>\
<div class=\"mleg\"><span class=\"p\">✓ 合格 {passed}</span><span class=\"f\">× 不合格 {failed}</span><span class=\"n\">－ 未実行 {not_run}</span><span class=\"z\">？ 結果なし {unknown}</span></div></div>",
        part("p", passed),
        part("f", failed),
        part("n", not_run),
        part("z", unknown)
    );
    still_figure(&meter, "受入基準（合格の条件）ごとのテストの結果。色だけでなく、記号（✓ × － ？）でも区別しています。")
}

/// 合格の根拠・カバレッジ・静的解析の数。受領証が無ければ空。
pub fn quality_figure(given: &Materials, stage: &StageMaterial) -> String {
    let Some(receipt) = stage.receipt() else { return String::new() };
    still_figure(
        &format!("<div class=\"qgrid\">{}{}{}</div>", evidence_card(given, receipt), coverage_card(given, receipt), lint_card(receipt)),
        &format!(
            "コードの品質の指標。どれも sdh attest が受領証に残したもの。ファイルごとの割合と、指摘の一覧は<a href=\"{}\">全文の「品質の指標」</a>にあります。",
            detail_href(&stage.name, QUALITY, "")
        ),
    )
}

fn evidence_card(given: &Materials, receipt: &Receipt) -> String {
    let (with, all) = evidence_count(given, receipt);
    let missing = if with < all { "<span class=\"whymiss\">残りは、何を確認して合格としたかを辿れません。</span>" } else { "" };
    format!("<div class=\"qcard\"><div class=\"qh\">合格の根拠</div><div class=\"mbig\"><b data-count=\"{with}\">{with}</b> / {all} 件</div><p>テストが、確認した実際の値を出力し、受領証に残っている受入基準の数。{missing}</p></div>")
}

fn coverage_card(given: &Materials, receipt: &Receipt) -> String {
    let Some(coverage) = &receipt.coverage else {
        return "<div class=\"qcard\"><div class=\"qh\">カバレッジ</div><p class=\"whymiss\">記録していません（sdh attest --coverage）。</p></div>".to_string();
    };
    let mut rows = String::new();
    for (context, covered) in coverage_by_context(given, coverage) {
        let share = percent(covered);
        let (name, color) = if context.is_empty() { ("割り当てなし".to_string(), "var(--mut)") } else { (context_title(given, &context), context_color(given, &context)) };
        rows.push_str(&format!("<div class=\"qrow\"><span class=\"qn\">{}</span><span class=\"qbar\"><span style=\"width:{share:.1}%;background:{color}\"></span></span><span class=\"qv\">{share:.1}%</span></div>", esc(&name)));
    }
    let total = coverage.total();
    format!(
        "<div class=\"qcard\"><div class=\"qh\">カバレッジ</div><div class=\"mbig\"><b>{:.1}</b>%</div><p>テストで実行された{}の割合（{} / {}）。コンテキストごと：</p>{rows}</div>",
        percent(total),
        coverage_unit(coverage),
        total.hit,
        total.total
    )
}

fn lint_card(receipt: &Receipt) -> String {
    let Some(lint) = &receipt.lint else {
        return "<div class=\"qcard\"><div class=\"qh\">静的解析</div><p class=\"whymiss\">記録していません（sdh attest --lint）。</p></div>".to_string();
    };
    let count = lint.findings.len();
    format!("<div class=\"qcard\"><div class=\"qh\">静的解析</div><div class=\"mbig\"><b data-count=\"{count}\">{count}</b> 件</div><p>{}。{}。</p></div>", esc(&lint.tools.join("・")), lint_counts(lint))
}

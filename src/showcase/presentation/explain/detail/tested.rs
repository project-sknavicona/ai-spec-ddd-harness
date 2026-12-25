//! 実装と検証の全文：受入基準ごとに、期待する結果・実際の結果・判定と根拠を並べる。
//! 要求の理由などは、機能仕様の全文に任せる。

use std::sync::LazyLock;

use regex::Regex;

use super::feature::{EXPECTED, acceptances_of, acceptances_without_requirement};
use super::test_excerpt::test_excerpt;
use crate::attestation::domain::acceptance_id::AcceptanceId;
use crate::attestation::domain::receipt::Receipt;
use crate::attestation::domain::outcome::TestOutcome;
use crate::showcase::domain::materials::{Materials, Verified, result_of};
use crate::showcase::presentation::explain::escape::{code, esc, head_of};
use crate::showcase::presentation::explain::labels::result_label;
use crate::showcase::presentation::explain::parts::detail_href;
use crate::showcase::presentation::explain::writer::PageWriter;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::feature::{Acceptance, Feature};

/// コミットの ID の、画面に出す部分。
pub fn short_commit(commit: &str) -> String {
    commit.chars().take(12).collect()
}

/// 受入基準の結果の札。空の名前は「結果なし」。
pub fn result_badge(result: &str) -> String {
    let class = match result {
        "pass" => "ok",
        "fail" => "ng",
        _ => "na",
    };
    format!("<span class=\"res {class}\">{}</span>", result_label(result))
}

/// 機能仕様 1 つの検証の結果。
pub fn tested_feature(page: &mut PageWriter, given: &Materials, f: &Feature, verified: &Verified) {
    page.h2(&format!("feat-{}", f.id), &format!("機能仕様 {}：{} の検証", f.id, f.title));
    page.push(&format!(
        "<p class=\"lead2\">目的・要求の理由・関わるものは、<a href=\"{}\">機能仕様の全文</a>にあります。ここには、受入基準ごとに、期待する結果と、テストが記録した実際の結果と、合格と判定した根拠を並べます。</p>",
        detail_href(&BundleName::of_stage(Stage::Feature), &f.id, "")
    ));
    page.push(&receipt_caution(verified));
    if let Some(receipt) = verified.shown_receipt() {
        page.push(&format!(
            "<p class=\"facts\">受領証：コミット <code>{}</code>{}・{}・環境 {}・コマンド <code class=\"wrap\">{}</code></p>",
            esc(&short_commit(&receipt.commit)),
            if receipt.dirty { "（コミットしていない変更あり）" } else { "" },
            esc(&receipt.at),
            page.values.or_dash(&receipt.env),
            esc(&head_of(&receipt.command.join(" "), 160))
        ));
    }
    let without_requirement = (format!("sec-ac-other-{}", f.id), "要求の無い受入基準");
    for r in &f.requirements {
        // ID の無い要求は指せないので、その受入基準は、要求の無いものとして並べる
        if r.id.is_empty() {
            page.h3(&without_requirement.0, without_requirement.1);
        } else {
            page.h3_labeled(&format!("req-{}", r.id), &format!("要求 {}", r.id), &format!("要求 {}：{}", r.id, head_of(&r.ears, 30)));
            page.push(&format!("<p class=\"vreq\">{}</p>", page.values.text(&r.ears)));
        }
        acceptance_table(page, given, verified, &acceptances_of(f, &r.id));
    }
    let orphans = acceptances_without_requirement(f);
    if !orphans.is_empty() {
        page.h3(&without_requirement.0, without_requirement.1);
        acceptance_table(page, given, verified, &orphans);
    }
}

fn acceptance_table(page: &mut PageWriter, given: &Materials, verified: &Verified, acceptances: &[&Acceptance]) {
    if acceptances.is_empty() {
        return;
    }
    page.table_head(&["受入基準", "前提と操作", EXPECTED, "実際の結果（テストの記録）", "判定と根拠"]);
    for a in acceptances {
        let cells = [
            code(&a.id),
            format!("{}<div class=\"vwhen\"><b>操作</b>：{}</div>", page.values.text(&a.given), page.values.text(&a.when)),
            page.values.text(&a.then),
            actual_result(verified, &a.id),
            judgement(given, verified.shown_receipt(), &a.id),
        ];
        page.tr(&format!("ac-{}", a.id), &format!("受入基準 {}：{}", a.id, head_of(&a.then, 30)), &cells);
    }
    page.table_end();
}

fn tests_of<'a>(receipt: Option<&'a Receipt>, id: &str) -> Vec<(&'a str, &'a TestOutcome)> {
    receipt.map(|receipt| receipt.tests_of(&AcceptanceId::new(id))).unwrap_or_default()
}

/// テストが出力した、確認した値。無ければ、無い理由。
fn actual_result(verified: &Verified, id: &str) -> String {
    let receipt = verified.shown_receipt();
    let tests = tests_of(receipt, id);
    let printed: String = tests.iter().filter_map(|(name, _)| receipt?.evidence.get(*name)).map(|output| printed_values(output)).collect();
    if !printed.is_empty() {
        return printed;
    }
    let missing = match (receipt.is_some(), tests.is_empty()) {
        (false, _) => "まだテストを実行していません。",
        (true, true) if verified.shows_old_receipt() => "この受領証には、この受入基準のテストの結果がありません（受領証の後に追加したか、テストに結び付いていません）。",
        (true, true) => "結び付くテストがありません。",
        (true, false) => "テストが、確認した実際の値を出力していません。合格の根拠を辿れません（テストの中で、実際の値を出力する）。",
    };
    format!("<div class=\"whymiss\">{missing}</div>")
}

/// 判定と、根拠のテストの名前・結果・コード。
fn judgement(given: &Materials, receipt: Option<&Receipt>, id: &str) -> String {
    let mut html = result_badge(receipt.and_then(|receipt| result_of(receipt, id)).unwrap_or(""));
    let tests = tests_of(receipt, id);
    if tests.is_empty() {
        html.push_str("<div class=\"dim\">結び付くテストが受領証にありません（根拠を辿れない）</div>");
    }
    for (name, outcome) in tests {
        html.push_str(&format!("<div class=\"vtest\">{} <code class=\"wrap\">{}</code></div>", outcome_mark(outcome), esc(name)));
        let Some(file) = receipt.and_then(|receipt| receipt.sources.get(name)) else { continue };
        let excerpt = given.test_sources.get(file).and_then(|text| test_excerpt(text, name));
        html.push_str(&match excerpt {
            Some((line, body)) => format!("<details class=\"vcode\"><summary>テストのコード（{}:{line}）</summary><pre class=\"verb\">{}</pre></details>", esc(file), esc(&body)),
            None => format!("<div class=\"dim\">テストのファイル：<code class=\"wrap\">{}</code></div>", esc(file)),
        });
    }
    html
}

fn outcome_mark(outcome: &TestOutcome) -> &'static str {
    match outcome.name() {
        "pass" => "<span class=\"mk ok\" title=\"合格\">✓</span>",
        "fail" => "<span class=\"mk ng\" title=\"不合格\">×</span>",
        _ => "<span class=\"mk na\" title=\"実行なし\">－</span>",
    }
}

/// 受領証が今のコードのものと言えないときの断り書き。言えるなら空。
pub fn receipt_caution(verified: &Verified) -> String {
    match verified.shown_receipt() {
        None => "<p class=\"warnbox\">テストの受領証がまだありません。sdh attest でテストを実行すると、「実際の結果」に、テストが確認した値が出ます。</p>".into(),
        Some(old) if verified.shows_old_receipt() => format!(
            "<p class=\"warnbox\">今のコミットでは、まだテストの記録（受領証）を作っていません。下の「実際の結果」は、いちばん新しい受領証（コミット {}・{}）のものです。その後に変えた仕様やコードの結果ではありません。</p>",
            code(&short_commit(&old.commit)),
            esc(&old.at.chars().take(16).collect::<String>())
        ),
        Some(receipt) if receipt.dirty => {
            "<p class=\"warnbox\">この受領証は、コミットしていない変更がある状態で作られています。下の結果が、今のコードのものとは限りません。</p>".into()
        }
        Some(_) => String::new(),
    }
}

/// テストの出力の行から、ファイルの場所（`x_test.go:12:`）と「実際:」を除く。同じ行は 1 回だけ出す。
fn printed_values(output: &str) -> String {
    static HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:\S+\.\w+:\d+:\s*)?(?:実際[:：]\s*)?").expect("出力の正規表現は正しい"));
    let mut lines: Vec<String> = vec![];
    for line in output.lines() {
        let line = HEAD.replace(line, "").trim_end().to_string();
        if !line.is_empty() && !lines.contains(&line) {
            lines.push(line);
        }
    }
    format!("<pre class=\"verb vact\">{}</pre>", esc(&lines.join("\n")))
}

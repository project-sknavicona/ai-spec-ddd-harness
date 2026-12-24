//! 検証の結果の節：テストの受領証と、AI レビューの記録。

use crate::attestation::domain::acceptance_id::AcceptanceId;
use crate::attestation::domain::receipt::Receipt;
use crate::showcase::domain::materials::{LaterCommit, Materials, StageMaterial, Verified, result_of};
use crate::showcase::presentation::explain::detail::quality::evidence_count;
use crate::showcase::presentation::explain::detail::tested::short_commit;
use crate::showcase::presentation::explain::escape::{code, esc};
use crate::showcase::presentation::explain::figure::tested::count_results;
use crate::showcase::presentation::explain::labels::{answer_label, result_label};
use crate::showcase::presentation::explain::parts::detail_href;
use crate::showcase::presentation::explain::writer::PageWriter;

/// 検証の結果。受領証が無ければ、無い理由を書く。
pub fn verified_section(page: &mut PageWriter, given: &Materials, stage: &StageMaterial, verified: &Verified) {
    page.h2("verify-receipt", "検証の結果（テストの受領証）");
    page.push("<p class=\"lead2\">受領証は、sdh attest がテストを実行した結果を、受入基準ごとの合否として記録したものです。下の表は、受領証から sdh コマンドが機械的に作りました。機能仕様ごとの件数は<a href=\"/s/verify\">実装と検証の概要</a>に、受入基準ごとの合否は全文の表の「判定と根拠」の列にあります。</p>");
    match &verified.receipt {
        None => page.push(&format!("<p class=\"warnbox\">受領証がありません：{}</p>", esc(&verified.missing))),
        Some(receipt) => {
            // 受領証そのものを疑う要判断事項があれば、合否より先に伝える
            if let Some(i) = stage.points.iter().position(|point| matches!(point.key.rule(), "V6" | "V2" | "V5")) {
                page.push(&format!("<p class=\"warnbox\">注意：下の合否には、確認が要る所があります（<a href=\"#q-{0}\">決めること {0}</a>）。</p>", i + 1));
            }
            receipt_facts(page, given, verified, receipt);
            evidence(page, given, stage, receipt);
            not_passed(page, given, stage, receipt);
        }
    }
    review(page, verified);
}

fn receipt_facts(page: &mut PageWriter, given: &Materials, verified: &Verified, receipt: &Receipt) {
    let counts = count_results(given, receipt);
    let command = if receipt.command.is_empty() { "―".to_string() } else { format!("<code class=\"wrap\">{}</code>", esc(&receipt.command.join(" "))) };
    let environment = match receipt.env.as_str() {
        "" => "受領証には記録がありません（sdh 0.4.0 より前の受領証。どの OS で動かしたかは、テストのコマンドと書いた人に確認する）".to_string(),
        env => format!("{}（sdh attest を動かした所。読み込んだ結果のファイルは、別の所で作られたことがある）", esc(env)),
    };
    page.push(&format!(
        "<table class=\"kv\"><tr><th>合否</th><td><b>{} 件の受入基準のうち、合格 {} 件</b>　不合格 {} 件　未実行 {} 件　結果なし {} 件</td></tr>\
<tr><th>テストしたコミット</th><td>{}　{}</td></tr><tr><th>コミットしていない変更</th><td>{}</td></tr><tr><th>実行した日時</th><td>{}</td></tr>\
<tr><th>テストのコマンド</th><td>{command}</td></tr><tr><th>結果の読み方</th><td>{}</td></tr>\
<tr><th>動かした環境</th><td>{environment}</td></tr></table>",
        counts.all,
        counts.passed,
        counts.failed,
        counts.not_run,
        counts.unknown,
        code(&short_commit(&verified.commit)),
        later_commits(verified),
        if receipt.dirty { "<span class=\"res ng\">あり（どのコードでテストしたかが定まらない）</span>" } else { "なし" },
        page.values.or_dash(&receipt.at),
        page.values.or_dash(&receipt.reader)
    ));
}

/// 受領証のコミットの後に、記録だけを足したコミットがあれば並べる。
fn later_commits(verified: &Verified) -> String {
    if verified.commit == verified.head {
        return "今のコミットと同じ".into();
    }
    let row = |commit: &LaterCommit| {
        let files = if commit.files.is_empty() { "―".to_string() } else { commit.files.iter().map(|file| code(file)).collect::<Vec<_>>().join(" ") };
        format!("<li>{} {}：{files}</li>", code(&commit.id), esc(&commit.subject))
    };
    let rows: String = verified.later.iter().map(row).collect();
    format!("今のコミット {} より前。その後のコミット（記録だけを追加したもの）：<ul class=\"later\">{rows}</ul>", code(&short_commit(&verified.head)))
}

/// 受入基準へのリンク。
fn acceptance_link(stage: &StageMaterial, (feature, id): (&str, &str)) -> String {
    format!("<a href=\"{}\">{}</a>", detail_href(&stage.name, feature, &format!("ac-{id}")), esc(id))
}

/// 合格の根拠：受入基準に結び付くテストが、受領証にあるか。
fn evidence(page: &mut PageWriter, given: &Materials, stage: &StageMaterial, receipt: &Receipt) {
    let acceptances = given.acceptances();
    let tests = |id: &str| receipt.tests_of(&AcceptanceId::new(id));
    let linked = acceptances.iter().filter(|(_, id)| !tests(id).is_empty()).count();
    let example = acceptances.iter().find_map(|(_, id)| tests(id).first().map(|(name, _)| esc(name)));
    page.h3("verify-evidence", "合格の根拠（どのテストで確認したか）");
    page.push(&format!(
        "<p>受領証 <code>.sdh/attest/{}.json</code> に、テスト {} 件の名前と結果が記録されています。受入基準 {} 件のうち、<b>結び付くテストがあるもの {linked} 件</b>（受入基準の ID を、テストの名前かコメントに書く。例：<code>{}</code>）。受入基準ごとのテストの名前と結果は、機能仕様ごとの全文の受入基準の表の「判定と根拠」の欄にあります。</p>",
        esc(&receipt.commit),
        receipt.tests.len(),
        acceptances.len(),
        example.unwrap_or_else(|| "―".into())
    ));
    if stage.points.iter().any(|point| point.key.rule() == "V6") {
        page.push("<p class=\"warnbox\">ただし、テストのコマンドは別の所で作った結果のファイルも読み込んでいます。受領証は、どのテストの結果がそのファイルから来たかを区別していません（その分は、この受領証を作ったときに動かしたテストとは限らない）。</p>");
    }
    page.push(&format!(
        "<p class=\"lead2\">テストが確認した実際の値を出力し、受領証に残っている受入基準は {} 件です（実際の値は、上の表の「実際の結果」の欄にあります）。</p>",
        evidence_count(given, receipt).0
    ));
    let unlinked: Vec<_> = acceptances.into_iter().filter(|(_, id)| result_of(receipt, id) == Some("pass") && tests(id).is_empty()).collect();
    page.push(&if unlinked.is_empty() {
        "<p>合格した受入基準は、どれも結び付くテストがあります。</p>".to_string()
    } else {
        let list: String = unlinked.iter().map(|acceptance| format!("<li>{}</li>", acceptance_link(stage, *acceptance))).collect();
        format!("<p class=\"warnbox\">合格なのに、結び付くテストが受領証に無い受入基準が {} 件あります（合格の根拠を辿れない）：</p><ul>{list}</ul>", unlinked.len())
    });
}

fn not_passed(page: &mut PageWriter, given: &Materials, stage: &StageMaterial, receipt: &Receipt) {
    let result = |id: &str| result_of(receipt, id).unwrap_or("");
    let left: Vec<_> = given.acceptances().into_iter().filter(|(_, id)| result(id) != "pass").collect();
    page.h3("verify-notpass", &format!("合格していない受入基準（{} 件）", left.len()));
    let list: String = left.iter().map(|acceptance| format!("<li>{}：{}</li>", acceptance_link(stage, *acceptance), result_label(result(acceptance.1)))).collect();
    page.push(&if list.is_empty() { "<p>ありません。すべての受入基準が合格しています。</p>".to_string() } else { format!("<ul>{list}</ul>") });
}

/// AI レビューの記録。
fn review(page: &mut PageWriter, verified: &Verified) {
    page.h2("verify-review", "AI レビューの記録");
    page.push("<p class=\"lead2\">AI レビュアー（書いた AI とは別の AI）が、仕様とコードの食い違いなどを探した記録です。直した指摘は、内容が変わってレビューし直すので記録に残りません。残るのは、直さずに残した指摘です。</p>");
    let Some(review) = &verified.review else {
        return page.push("<p class=\"dim\">記録がありません（sdh review で残します）。</p>");
    };
    let reviewers: Vec<&str> = review.reviewers.iter().map(|r| r.reviewer.as_str()).collect();
    let findings: Vec<_> = review.reviewers.iter().flat_map(|r| r.findings.iter().map(move |finding| (&r.reviewer, finding))).collect();
    page.push(&format!(
        "<table class=\"kv\"><tr><th>レビューの回数</th><td>{} 回目（前の回で直した指摘は、直したので記録に残っていない）</td></tr><tr><th>日時</th><td>{}</td></tr><tr><th>レビュアー</th><td>{}</td></tr><tr><th>直さずに残した指摘</th><td>{} 件（うち、直すか直さないかをまだ決めていないもの {} 件）</td></tr></table>",
        review.round,
        page.values.or_dash(&review.at),
        if reviewers.is_empty() { "―".to_string() } else { esc(&reviewers.join("、")) },
        findings.len(),
        review.open()
    ));
    if findings.is_empty() {
        return;
    }
    page.table_head(&["レビュアー", "指摘", "対処", "直さない理由"]);
    for (i, (reviewer, finding)) in findings.into_iter().enumerate() {
        let at = if finding.at.is_empty() { String::new() } else { format!("<div class=\"dim\">{}</div>", esc(&finding.at)) };
        let cells = [
            esc(reviewer),
            format!("{}{at}", page.values.text(&finding.summary)),
            esc(answer_label(&finding.answer)),
            page.values.or_dash(&finding.reason),
        ];
        page.tr(&format!("verify-finding-{}", i + 1), &format!("残した指摘 {}", i + 1), &cells);
    }
    page.table_end();
}

//! 集約 Report：判定の結果。指摘の並びと合否は、作るときにここで決める。

use std::cmp::Ordering;
use std::collections::HashSet;

use super::comparison::Comparison;
use super::deferred::DeferredFinding;
use super::finding::{Finding, Severity, Strength};
use super::law::LawOutcome;
use crate::observation::domain::unobserved::Unobserved;

/// どの結果にも付ける「主張しないこと」。
pub const NON_CLAIMS: [&str; 4] =
    ["振る舞いが正しいこと", "テストの内容が受入基準と合っていること", "目視に漏れが無いこと", "AI の領域が人の領域と意味の上で食い違っていないこと"];

/// 合否（INV-0501-THREE-VERDICTS）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// 合格
    Pass,
    /// 条件付きの合格：エラーは無いが、確認していないことか、仮定・目視に基づくことがある
    PassWithBoundary,
    /// 不合格
    Fail,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Verdict::Pass => "pass",
            Verdict::PassWithBoundary => "pass_with_boundary",
            Verdict::Fail => "fail",
        }
    }

    fn of(findings: &[Finding], unobserved: &[Unobserved], assumptions: &[String]) -> Verdict {
        let not_verified = |f: &Finding| f.strength != Strength::Verified;
        if findings.iter().any(|f| f.severity == Severity::Error) {
            Verdict::Fail
        } else if !unobserved.is_empty() || !assumptions.is_empty() || findings.iter().any(not_verified) {
            Verdict::PassWithBoundary
        } else {
            Verdict::Pass
        }
    }
}

/// 検査範囲の情報。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldInfo {
    /// 検査範囲（field）の確認が有効か
    pub examined: bool,
    /// 戦術設計（model）の確認が有効か。検査範囲は、そこでもう一度確認される
    pub approved: bool,
    /// spec/field.yaml のハッシュ値。ファイルを読めなければ空
    pub digest: String,
    /// 検査するコンテキスト。名前の順
    pub contexts: Vec<String>,
}

/// 判定の結果。作った後に中身を変えると合否と合わなくなるので、変えるときは [`Report::new`] で作り直す。
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub verdict: Verdict,
    pub field: FieldInfo,
    pub findings: Vec<Finding>,
    pub unobserved: Vec<Unobserved>,
    pub assumptions: Vec<String>,
    /// 保留した指摘。出力には、同じ内容の未観測だけを出す。確認（confirmation）と基点との比較が使う
    pub deferred: Vec<DeferredFinding>,
    /// 主張しないこと。検査対象外を含む
    pub non_claims: Vec<String>,
    /// 基点との比較。基点を指定したときだけある
    pub comparison: Option<Comparison>,
}

impl Report {
    /// 未観測と仮定の重複を除き、指摘を並べ、合否を決める。
    pub fn new(field: FieldInfo, outcome: LawOutcome, non_claims: Vec<String>) -> Report {
        let mut outcome = outcome;
        let mut seen = HashSet::new();
        outcome.unobserved.retain(|u| seen.insert((u.what.clone(), u.reason.clone())));
        let mut seen = HashSet::new();
        outcome.assumptions.retain(|a| seen.insert(a.clone()));
        outcome.findings.sort_by(compare);
        let LawOutcome { findings, unobserved, assumptions, deferred } = outcome;
        let verdict = Verdict::of(&findings, &unobserved, &assumptions);
        Report { verdict, field, findings, unobserved, assumptions, deferred, non_claims, comparison: None }
    }

    /// 基点の結果との比較を付ける。before と deferred_before は、同じ今日の日付で判定した基点の指摘と、保留した指摘（基点に仕様が無ければ空）、base は基点に指定したコミットの名前。
    pub fn compared_with(self, base: &str, before: &[Finding], deferred_before: &[DeferredFinding]) -> Report {
        let comparison = Comparison::of(base, (before, deferred_before), (&self.findings, &self.deferred));
        Report { comparison: Some(comparison), ..self }
    }

    /// 基点に無い指摘だけを残し、合否を決め直す（POL-0504-NEW-ONLY）。未観測と仮定は残す。比較していなければ、そのまま返す。
    pub fn new_only(self) -> Report {
        let Some(findings) = self.comparison.as_ref().map(|c| c.new.clone()) else { return self };
        Report { verdict: Verdict::of(&findings, &self.unobserved, &self.assumptions), findings, ..self }
    }
}

/// 指摘の並び：エラーが先、次に法則・位置・メッセージの順。
fn compare(a: &Finding, b: &Finding) -> Ordering {
    let place = |f: &Finding| f.trace.join(",");
    (a.severity, &a.law).cmp(&(b.severity, &b.law)).then_with(|| {
        let (at, bt) = (place(a), place(b));
        // 位置の書き方が違えば、位置として同じ順でもメッセージでは並べない（0.9.19 と同じ）
        if at == bt { a.message.cmp(&b.message) } else { file_and_line(&at).cmp(&file_and_line(&bt)) }
    })
}

/// 位置をカンマで連結した文字列を、最後の `:` の前と、後の先頭の整数に分ける。整数が無ければ全体と 0。
fn file_and_line(place: &str) -> (&str, i64) {
    let line = |text: &str| {
        let end = text.find(|c: char| !c.is_ascii_digit() && c != '-' && c != '+').unwrap_or(text.len());
        text[..end].parse::<i64>().ok()
    };
    place.rsplit_once(':').and_then(|(file, rest)| Some((file, line(rest)?))).unwrap_or((place, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_the_joined_place() {
        for (place, want) in [("a.yaml:10", ("a.yaml", 10)), ("a:3,b.yaml", ("a", 3)), ("a:1,b:2", ("a:1,b", 2)), ("a", ("a", 0)), ("a:x", ("a:x", 0)), ("a:+-1", ("a:+-1", 0))] {
            assert_eq!(file_and_line(place), want, "{place}");
        }
    }

    #[test]
    fn repeated_unobserved_and_assumptions_are_kept_once() {
        let unobserved = vec![Unobserved::new("b", "r"), Unobserved::new("a", "r"), Unobserved::new("b", "r")];
        let report = Report::new(FieldInfo::default(), LawOutcome { unobserved, assumptions: vec!["y".into(), "x".into(), "y".into()], ..Default::default() }, vec![]);
        assert_eq!(report.unobserved.iter().map(|u| u.what.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!(report.assumptions, ["y", "x"]);
    }
}

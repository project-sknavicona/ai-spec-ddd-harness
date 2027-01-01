//! 集約 Review：AI レビュアーの結果の記録（spec/reviews/）。
//! レビューした内容のハッシュ値を持ち、内容が変われば、今の内容のレビューとして扱わない（INV-0617-CURRENT）。

use super::level::{LEVEL_NAMES, FindingLevel};
use super::signoff::{RecordedFile, files_to_yaml};
use crate::foundation::domain::yaml_write::YamlValue;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::verdict::domain::confirmed::{LeftFinding, LeftFindingAnswer};

type CodeDigest = crate::observation::domain::code_digest::CodeDigest;

const FORMAT: &str = "sdh/review@1";
/// 検査範囲のコード全体のハッシュ値を入れる項目の名前。実装と検証のレビューは、コードも見るため。
const CODE_ENTRY: &str = "code#field";

/// まだ対応していない。
const OPEN: &str = "open";
/// 意図どおりなので直さない。
const DECLINED: &str = "declined";
/// 指摘の誤り。
const FALSE_POSITIVE: &str = "false_positive";
const ANSWERS: [&str; 3] = [OPEN, DECLINED, FALSE_POSITIVE];
/// 指摘の根拠：実際に確かめた（confirmed）か、論理的に起きる（logical）か。
const BASES: [&str; 2] = ["confirmed", "logical"];

/// AI レビューの記録。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Review {
    pub format: String,
    pub bundle: String,
    /// 何回目のレビューか。内容を直してレビューし直すと増え、審査・承認が済むと 1 に戻る
    pub round: i64,
    pub at: String,
    pub tool_version: String,
    pub files: Vec<RecordedFile>,
    pub reviews: Vec<ReviewerResult>,
}

/// レビュアー 1 つの結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReviewerResult {
    pub reviewer: String,
    /// 直さずに残した指摘
    pub findings: Vec<ReviewFinding>,
}

/// AI レビュアーの指摘のうち、直さずに残したもの。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReviewFinding {
    pub summary: String,
    /// 指摘の位置。無ければ空
    pub at: String,
    /// 指摘のレベル。前のバージョンの記録では空
    pub level: String,
    /// `confirmed` か `logical`。前のバージョンの記録では空
    pub basis: String,
    /// `open`・`declined`・`false_positive` のどれか
    pub resolution: String,
    /// 直さない理由。`open` でなければ要る
    pub reason: String,
}

/// `sdh review --from` で受け取る、レビュアーの結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReviewInput {
    pub reviews: Vec<ReviewerResult>,
}

crate::yaml_fields!(ReviewFinding { summary: "summary", at: "at", level: "level", basis: "basis", resolution: "resolution", reason: "reason" });
crate::yaml_fields!(ReviewerResult { reviewer: "reviewer", findings: "findings" });
crate::yaml_fields!(Review {
    format: "format",
    bundle: "bundle",
    round: "round",
    at: "at",
    tool_version: "tool_version",
    files: "files",
    reviews: "reviews",
});
crate::yaml_fields!(ReviewInput { reviews: "reviews" });

/// 工程ごとの、結果が要るレビュアー。空なら、その工程にレビューの記録は要らない。
pub fn required_reviewers(stage: Stage) -> &'static [&'static str] {
    match stage {
        Stage::Field | Stage::Strategy | Stage::Principles => &[],
        Stage::Model => &["spec-reviewer", "domain-reviewer", "flow-reviewer"],
        Stage::Feature => &["spec-reviewer", "domain-reviewer"],
        Stage::Verify => &["code-reviewer", "domain-reviewer"],
        Stage::Change => &["spec-reviewer"],
    }
}

/// 検査範囲のコード全体を、レビューした内容の 1 項目にする。
pub fn code_entry(digest: &CodeDigest) -> RecordedFile {
    RecordedFile { path: CODE_ENTRY.into(), blob: digest.to_string() }
}

/// 結果があるレビュアーか。
fn has_result(reviews: &[ReviewerResult], reviewer: &str) -> bool {
    reviews.iter().any(|r| r.reviewer == reviewer)
}

impl ReviewInput {
    /// 要るレビュアーの結果がそろい、指摘の形が正しいか（INV-0616-ALL-REVIEWERS）。
    pub fn check(&self, stage: Stage) -> Result<(), String> {
        if let Some(missing) = required_reviewers(stage).iter().find(|need| !has_result(&self.reviews, need)) {
            return Err(format!("レビュアー {missing} の結果がありません（指摘が無いときも、findings: [] として書きます）"));
        }
        self.reviews.iter().try_for_each(ReviewerResult::check)
    }
}

impl ReviewerResult {
    fn check(&self) -> Result<(), String> {
        if self.reviewer.trim().is_empty() {
            return Err("reviewer（レビュアーの名前）が空です".into());
        }
        for (i, finding) in self.findings.iter().enumerate() {
            finding.check().map_err(|problem| format!("{} の指摘 {}：{problem}", self.reviewer, i + 1))?;
        }
        Ok(())
    }
}

impl ReviewFinding {
    fn check(&self) -> Result<(), String> {
        if self.summary.trim().is_empty() {
            Err("summary（指摘の内容）が空です".into())
        } else if FindingLevel::parse(&self.level).is_none() {
            Err(format!("level（指摘のレベル）は {LEVEL_NAMES} のどれかです"))
        } else if !BASES.contains(&self.basis.as_str()) {
            Err(format!("basis（指摘の根拠）は {} です", BASES.join(" か ")))
        } else if !ANSWERS.contains(&self.resolution.as_str()) {
            Err(format!("resolution は {} のどれかです", ANSWERS.join("・")))
        } else if !self.is_open() && self.reason.trim().is_empty() {
            Err("直さない指摘には、reason（理由）が要ります".into())
        } else {
            Ok(())
        }
    }

    pub fn is_open(&self) -> bool {
        self.resolution == OPEN
    }

    /// 対応の区分。決まった区分以外の値は、書かれた文字のまま渡す。
    pub fn answer(&self) -> LeftFindingAnswer {
        match self.resolution.as_str() {
            OPEN => LeftFindingAnswer::Open,
            DECLINED => LeftFindingAnswer::Declined,
            FALSE_POSITIVE => LeftFindingAnswer::FalsePositive,
            other => LeftFindingAnswer::Other(other.into()),
        }
    }

    fn to_yaml(&self) -> YamlValue {
        let mut items: Vec<(&str, YamlValue)> = vec![("summary", self.summary.as_str().into())];
        if !self.at.is_empty() {
            items.push(("at", self.at.as_str().into()));
        }
        for (name, value) in [("level", &self.level), ("basis", &self.basis)] {
            if !value.is_empty() {
                items.push((name, value.as_str().into()));
            }
        }
        items.push(("resolution", self.resolution.as_str().into()));
        if !self.reason.is_empty() {
            items.push(("reason", self.reason.as_str().into()));
        }
        YamlValue::map(items)
    }
}

impl Review {
    pub fn new(bundle: &BundleName, round: i64, at: &str, tool_version: &str, files: Vec<RecordedFile>, input: ReviewInput) -> Review {
        Review {
            format: FORMAT.into(),
            bundle: bundle.to_string(),
            round,
            at: at.into(),
            tool_version: tool_version.into(),
            files,
            reviews: input.reviews,
        }
    }

    /// この記録の後に、内容 files をレビューした記録の回数。
    /// is_signed は、この記録の内容（コードを除く）が、審査か承認の記録と同じか。同じなら、新しい変更の 1 回目とする。
    pub fn next_round(&self, files: &[RecordedFile], is_signed: &dyn Fn(&[RecordedFile]) -> bool) -> i64 {
        let own = self.round.max(1);
        if self.files == files {
            return own;
        }
        let spec: Vec<RecordedFile> = self.files.iter().filter(|f| f.path != CODE_ENTRY).cloned().collect();
        if is_signed(&spec) { 1 } else { own + 1 }
    }

    /// 確認の前に直すこと。無ければ空。current は、今の内容。
    pub fn problems(&self, bundle: &BundleName, current: Result<Vec<RecordedFile>, String>) -> Vec<String> {
        let mut problems = vec![];
        if self.format != FORMAT || self.bundle != bundle.to_string() {
            problems.push("AI レビューの記録の形（format・bundle）が、保存場所と合っていません".to_string());
        }
        match current {
            Ok(files) if files == self.files => {}
            Ok(_) => problems.push("AI レビューの後に、内容が変わっています。レビューし直して、記録し直してください".into()),
            Err(reason) => problems.push(reason),
        }
        let missing = required_reviewers(bundle.stage()).iter().filter(|need| !has_result(&self.reviews, need));
        problems.extend(missing.map(|need| format!("レビュアー {need} の結果が、AI レビューの記録にありません")));
        let open = self.left().filter(|(_, finding)| finding.is_open()).count();
        if open > 0 {
            problems.push(format!("対処していない AI レビューの指摘が {open} 件あります"));
        }
        problems
    }

    /// 残した指摘と、そのレビュアー。
    pub fn left(&self) -> impl Iterator<Item = (&str, &ReviewFinding)> {
        self.reviews.iter().flat_map(|r| r.findings.iter().map(|f| (r.reviewer.as_str(), f)))
    }

    /// 判定に渡す形の、残した指摘。
    pub fn left_findings(&self, bundle: &BundleName) -> Vec<LeftFinding> {
        let left = |(reviewer, f): (&str, &ReviewFinding)| LeftFinding {
            bundle: bundle.clone(),
            reviewer: reviewer.into(),
            summary: f.summary.clone(),
            at: f.at.clone(),
            answer: f.answer(),
            reason: f.reason.clone(),
        };
        self.left().map(left).collect()
    }

    pub fn to_yaml(&self) -> YamlValue {
        let result = |r: &ReviewerResult| {
            YamlValue::map([("reviewer", r.reviewer.as_str().into()), ("findings", YamlValue::Seq(r.findings.iter().map(ReviewFinding::to_yaml).collect()))])
        };
        YamlValue::map([
            ("format", self.format.as_str().into()),
            ("bundle", self.bundle.as_str().into()),
            ("round", self.round.into()),
            ("at", self.at.as_str().into()),
            ("tool_version", self.tool_version.as_str().into()),
            ("files", files_to_yaml(&self.files)),
            ("reviews", YamlValue::Seq(self.reviews.iter().map(result).collect())),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_written_answer_as_is() {
        let answers = [
            (OPEN, LeftFindingAnswer::Open),
            (DECLINED, LeftFindingAnswer::Declined),
            (FALSE_POSITIVE, LeftFindingAnswer::FalsePositive),
            ("fixed", LeftFindingAnswer::Other("fixed".into())),
            ("", LeftFindingAnswer::Other(String::new())),
        ];
        for (written, want) in answers {
            let finding = ReviewFinding { resolution: written.into(), ..Default::default() };
            let review = Review { reviews: vec![ReviewerResult { reviewer: "r".into(), findings: vec![finding] }], ..Default::default() };
            assert_eq!(review.left_findings(&BundleName::of_stage(Stage::Verify))[0].answer, want);
        }
    }
}

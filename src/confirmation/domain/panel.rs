//! 集約 Panel：AI の合議の、票と結果の記録（spec/panels/）。

use std::collections::BTreeSet;

use super::delegation::Delegation;
use super::level::{LEVEL_NAMES, FindingLevel};
use super::signoff::{RecordedFile, SignedBy, Signoff, files_to_yaml, sorted_by_path};
use crate::foundation::domain::yaml_write::YamlValue;
use crate::specification::domain::bundle::BundleName;

const FORMAT: &str = "sdh/panel@1";
/// 合議で確認した記録の、確認した人（by）。
pub const PANEL_BY: &str = "ai-panel";
/// 続けて通らなかった合議の回数の上限。達したら、人に確認してもらう（INV-0613-STOP-AT-THREE）。
pub const MAX_ROUNDS: i64 = 3;

/// 立場と、その票の数の組。
struct Members {
    stances: [(&'static str, usize); 3],
    text: &'static str,
}

/// 今の合議：賛成派・中立・反対派が 1 票ずつ（INV-0XAY09RG-THREE-VOTES）。
const THREE: Members = Members { stances: [("advocate", 1), ("neutral", 1), ("skeptic", 1)], text: "賛成派 1・中立 1・反対派 1" };
/// 前のバージョンが記録した合議（INV-0611-FIVE-VOTES）。根拠として確かめるときだけ使う。
const FIVE: Members = Members { stances: [("advocate", 2), ("neutral", 1), ("skeptic", 2)], text: "賛成派 2・中立 1・反対派 2" };

impl Members {
    fn votes(&self) -> usize {
        self.stances.iter().map(|(_, count)| count).sum()
    }
}

const APPROVE: &str = "approve";
const REJECT: &str = "reject";
const APPROVED: &str = "approved";
const REJECTED: &str = "rejected";

/// 合議の 1 票。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vote {
    /// 票を入れた AI の名前
    pub panelist: String,
    /// `advocate`・`neutral`・`skeptic` のどれか
    pub stance: String,
    /// `approve` か `reject`
    pub vote: String,
    pub reason: String,
    /// 気になったこと。賛成でも書ける
    pub concerns: Vec<String>,
}

/// 残っている要判断事項を、そのままでよいとする理由。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelItem {
    /// 項目の鍵
    pub key: String,
    pub reason: String,
}

/// `sdh panel --from` で受け取る、合議の結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelInput {
    pub votes: Vec<Vote>,
    pub items: Vec<PanelItem>,
}

/// 合議の記録。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Panel {
    pub format: String,
    pub bundle: String,
    pub story: String,
    /// 根拠にした委任の日時
    pub delegation: String,
    /// 続けて何回目の合議か。通ると、次は 1 に戻る
    pub round: i64,
    /// `approved` か `rejected`
    pub result: String,
    pub at: String,
    pub tool_version: String,
    pub files: Vec<RecordedFile>,
    pub votes: Vec<Vote>,
}

crate::yaml_fields!(Vote { panelist: "panelist", stance: "stance", vote: "vote", reason: "reason", concerns: "concerns" });
crate::yaml_fields!(PanelItem { key: "key", reason: "reason" });
crate::yaml_fields!(PanelInput { votes: "votes", items: "items" });
crate::yaml_fields!(Panel {
    format: "format",
    bundle: "bundle",
    story: "story",
    delegation: "delegation",
    round: "round",
    result: "result",
    at: "at",
    tool_version: "tool_version",
    files: "files",
    votes: "votes",
});

impl Vote {
    pub fn is_reject(&self) -> bool {
        self.vote == REJECT
    }

    /// 1 票の形を確かめる。is_new は、同じ名前の票が前に無いか。
    fn check(&self, is_new: bool) -> Result<(), String> {
        if self.panelist.trim().is_empty() {
            Err("panelist（票を入れた AI の名前）が空です".into())
        } else if !is_new {
            Err(format!("panelist {} が重なっています。1 体が 1 票です", self.panelist))
        } else if self.vote != APPROVE && self.vote != REJECT {
            Err("vote は approve（賛成）か reject（反対）です".into())
        } else if self.reason.trim().is_empty() {
            Err("reason（票の理由）が空です".into())
        } else {
            Ok(())
        }
    }

    /// 気になったことのレベル（INV-0XAY09SF-CONCERN-LEVEL）。
    fn check_levels(&self) -> Result<(), String> {
        let levels: Option<Vec<FindingLevel>> = self.concerns.iter().map(|c| FindingLevel::split(c).map(|(level, _)| level)).collect();
        let Some(levels) = levels else {
            return Err(format!("concerns は、指摘のレベル（{LEVEL_NAMES}）で始めます（レベル名の後にコロン）"));
        };
        if self.is_reject() && !levels.iter().any(|level| *level >= FindingLevel::Medium) {
            return Err("反対の票には、Medium 以上の concerns が 1 件以上要ります".into());
        }
        Ok(())
    }

    fn to_yaml(&self) -> YamlValue {
        let mut items: Vec<(&str, YamlValue)> = vec![
            ("panelist", self.panelist.as_str().into()),
            ("stance", self.stance.as_str().into()),
            ("vote", self.vote.as_str().into()),
            ("reason", self.reason.as_str().into()),
        ];
        if !self.concerns.is_empty() {
            items.push(("concerns", YamlValue::strs(&self.concerns)));
        }
        YamlValue::map(items)
    }
}

/// 形を確かめた票の、賛成の数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    pub approvals: usize,
    /// 票の数
    pub total: usize,
}

impl Tally {
    /// これから記録する票を確かめる。3 票で、気になったことはレベル名で始め、反対の票には Medium 以上が要る。
    pub fn of(votes: &[Vote]) -> Result<Tally, String> {
        let tally = Tally::checked(votes, &THREE)?;
        for (i, vote) in votes.iter().enumerate() {
            vote.check_levels().map_err(|problem| format!("{} 票目：{problem}", i + 1))?;
        }
        Ok(tally)
    }

    /// 記録してある票を確かめる。前のバージョンが記録した 5 票も使える。気になったことのレベルは調べない。
    pub fn of_record(votes: &[Vote]) -> Result<Tally, String> {
        Tally::checked(votes, if votes.len() == FIVE.votes() { &FIVE } else { &THREE })
    }

    /// 票の数・立場ごとの数・名前の重なり・票と理由を確かめて、賛成を数える。
    fn checked(votes: &[Vote], members: &Members) -> Result<Tally, String> {
        let total = members.votes();
        if votes.len() != total {
            return Err(format!("票は {total} 票要ります（{}）。今は {} 票です", members.text, votes.len()));
        }
        for (stance, want) in members.stances {
            let got = votes.iter().filter(|v| v.stance == stance).count();
            if got != want {
                return Err(format!(
                    "立場 {stance} の票は {want} 票要ります（今は {got} 票）。立場は advocate（賛成派）・neutral（中立）・skeptic（反対派）です"
                ));
            }
        }
        let mut names = BTreeSet::new();
        for (i, vote) in votes.iter().enumerate() {
            let is_new = names.insert(vote.panelist.trim());
            vote.check(is_new).map_err(|problem| format!("{} 票目：{problem}", i + 1))?;
        }
        Ok(Tally { approvals: votes.iter().filter(|v| v.vote == APPROVE).count(), total })
    }

    /// 過半数が賛成か（INV-0612-MAJORITY）。
    pub fn is_passed(self) -> bool {
        self.approvals * 2 > self.total
    }

    pub fn rejections(self) -> usize {
        self.total - self.approvals
    }
}

impl PanelInput {
    /// 項目を、そのままでよいとする理由。書いていないか、空白だけなら None。
    pub fn reason_for(&self, key: &str) -> Option<&str> {
        self.items.iter().find(|item| item.key == key && !item.reason.trim().is_empty()).map(|item| item.reason.trim())
    }
}

impl Panel {
    pub fn new(bundle: &BundleName, delegation: &Delegation, round: i64, tally: Tally, signed: &SignedBy, files: Vec<RecordedFile>, votes: Vec<Vote>) -> Panel {
        Panel {
            format: FORMAT.into(),
            bundle: bundle.to_string(),
            story: delegation.story.clone(),
            delegation: delegation.at.clone(),
            round,
            result: if tally.is_passed() { APPROVED } else { REJECTED }.into(),
            at: signed.at.clone(),
            tool_version: signed.tool_version.clone(),
            files,
            votes,
        }
    }

    /// この合議までに、続けて通らなかった回数。通っていれば 0。
    pub fn failures_in_row(&self) -> i64 {
        if self.result == REJECTED { self.round.max(1) } else { 0 }
    }

    /// 次の合議が、続けて何回目か。この合議が通っていれば 1 に戻る。
    pub fn next_round(&self) -> i64 {
        self.failures_in_row() + 1
    }

    /// 通った合議か。
    pub fn is_passed(&self) -> bool {
        self.result == APPROVED
    }

    /// 日時 at に、name の工程成果物を通した合議か。
    pub fn passed_at(&self, name: &str, at: &str) -> bool {
        self.bundle == name && self.at == at && self.result == APPROVED
    }

    /// 今の版の形で、name の工程成果物の合議として書いたものか。
    pub fn is_of(&self, name: &str) -> bool {
        self.format == FORMAT && self.bundle == name
    }

    /// 審査・承認の記録 record の根拠として、この合議に足りないこと。委任は調べない。
    pub fn problems_as_ground(&self, record: &Signoff) -> Vec<String> {
        let mut problems = vec![];
        if !self.is_of(&record.bundle) {
            problems.push("AI の合議の記録の形（format・bundle）が、保存場所と合っていません".into());
        }
        if self.result != APPROVED {
            problems.push("AI の合議の記録が、通った（approved）ものではありません".into());
        }
        if sorted_by_path(self.files.clone()) != sorted_by_path(record.files.clone()) {
            problems.push("AI の合議で確認した内容と、記録の内容が違います".into());
        }
        match Tally::of_record(&self.votes) {
            Ok(tally) if tally.is_passed() => {}
            Ok(tally) => problems.push(format!("賛成が {} 票で、過半数になっていません", tally.approvals)),
            Err(reason) => problems.push(format!("票の形が違います：{reason}")),
        }
        problems
    }

    pub fn to_yaml(&self) -> YamlValue {
        YamlValue::map([
            ("format", self.format.as_str().into()),
            ("bundle", self.bundle.as_str().into()),
            ("story", self.story.as_str().into()),
            ("delegation", self.delegation.as_str().into()),
            ("round", self.round.into()),
            ("result", self.result.as_str().into()),
            ("at", self.at.as_str().into()),
            ("tool_version", self.tool_version.as_str().into()),
            ("files", files_to_yaml(&self.files)),
            ("votes", YamlValue::Seq(self.votes.iter().map(Vote::to_yaml).collect())),
        ])
    }
}

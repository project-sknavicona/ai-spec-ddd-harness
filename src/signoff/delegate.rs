//! 審査・承認を AI に任せる（委任）と、AI の合議（04 の「AI に任せる」）。
//!
//! 委任は、人が端末で `sdh delegate` を打って記録する（spec/delegations.yaml）。AI は自分で任せる設定にできない。
//! 委任が効くのは 1 回の作業（サイクル）だけ：新しく作る・機能を足すときは実装と検証（verify）の確かめまで、
//! 変更要求のときは、そのストーリーの変更要求（change:<ID>）の確かめまで。そこまで確かめたら使い終わり、
//! 次の作業を始めるときは、人がもう一度決める。
//!
//! 任されている間、工程成果物は、AI の合議（賛成派 2・中立 1・反対派 2 の 5 体の多数決）で確かめる。
//! sdh panel が票を検査し、過半数（3 票以上）が賛成なら、確かめた人を ai-panel として審査・承認の記録を書く。
//! 票は spec/panels/<工程成果物>.yaml に残し、CI（sdh ci signoffs）が、委任と票から記録を確かめ直す。

use std::path::Path;

use super::{FileBlob, Record};
use crate::spec::Spec;
use crate::util::join;
use crate::yaml::Out;

pub const DELEGATIONS_PATH: &str = "spec/delegations.yaml";
pub const DELEGATIONS_FORMAT: &str = "sdh/delegations@1";
pub const PANELS_DIR: &str = "spec/panels";
pub const PANEL_FORMAT: &str = "sdh/panel@1";
/// AI の合議で確かめた記録の、確かめた人（by）。
pub const PANEL_BY: &str = "ai-panel";
/// 同じ工程成果物で、合議が続けて通らなかったときの上限。超えたら、人に確かめてもらう。
pub const PANEL_MAX_ROUNDS: i64 = 3;

/// 作業の種類。委任がどこで使い終わるかを決める。
pub const CYCLE_NEW: &str = "new";
pub const CYCLE_CHANGE: &str = "change";

pub const STANCE_ADVOCATE: &str = "advocate";
pub const STANCE_NEUTRAL: &str = "neutral";
pub const STANCE_SKEPTIC: &str = "skeptic";
/// 合議の顔ぶれ（立場と人数）。
pub const PANEL_MEMBERS: &[(&str, usize)] = &[(STANCE_ADVOCATE, 2), (STANCE_NEUTRAL, 1), (STANCE_SKEPTIC, 2)];
pub const VOTE_APPROVE: &str = "approve";
pub const VOTE_REJECT: &str = "reject";

pub const RESULT_APPROVED: &str = "approved";
pub const RESULT_REJECTED: &str = "rejected";

/// 委任 1 件。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Delegation {
    /// 任せる作業のもとになったストーリー
    pub story: String,
    /// new（新しく作る・機能を足す。verify まで）/ change（変更要求。そのストーリーの change:<ID> まで）
    pub cycle: String,
    pub by: String,
    pub at: String,
    /// 人が途中でやめたとき（sdh delegate --revoke）
    pub revoked_at: String,
}

/// 委任の記録（spec/delegations.yaml）。sdh delegate だけが書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Delegations {
    pub format: String,
    pub delegations: Vec<Delegation>,
}

crate::yaml_struct!(Delegation { story: String = "story", cycle: String = "cycle", by: String = "by", at: String = "at", revoked_at: String = "revoked_at" });
crate::yaml_struct!(Delegations { format: String = "format", delegations: Vec<Delegation> = "delegations" });

impl Delegations {
    pub fn to_yaml(&self) -> Out {
        let one = |d: &Delegation| {
            let mut kv = vec![
                ("story".to_string(), Out::Str(d.story.clone())),
                ("cycle".into(), Out::Str(d.cycle.clone())),
                ("by".into(), Out::Str(d.by.clone())),
                ("at".into(), Out::Str(d.at.clone())),
            ];
            if !d.revoked_at.is_empty() {
                kv.push(("revoked_at".into(), Out::Str(d.revoked_at.clone())));
            }
            Out::Map(kv)
        };
        Out::Map(vec![
            ("format".into(), Out::Str(DELEGATIONS_FORMAT.into())),
            ("delegations".into(), Out::Seq(self.delegations.iter().map(one).collect())),
        ])
    }
}

/// 委任の記録を読む。無ければ空。
pub fn load_delegations(root: &Path) -> Result<Delegations, String> {
    let b = match std::fs::read(join(root, DELEGATIONS_PATH)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Delegations::default()),
        Err(e) => return Err(e.to_string()),
    };
    crate::yaml::from_str(&String::from_utf8_lossy(&b)).map_err(|e| format!("{DELEGATIONS_PATH} を読めません: {e}"))
}

pub fn save_delegations(root: &Path, d: &Delegations) -> Result<String, String> {
    let abs = join(root, DELEGATIONS_PATH);
    if let Some(p) = abs.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    std::fs::write(&abs, crate::yaml::emit(&d.to_yaml())).map_err(|e| e.to_string())?;
    Ok(DELEGATIONS_PATH.into())
}

fn time_of(at: &str) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    chrono::DateTime::parse_from_rfc3339(at).ok()
}

/// a が b より前（同時を含む）か。読めない日時は前とみなさない。
pub fn not_after(a: &str, b: &str) -> bool {
    matches!((time_of(a), time_of(b)), (Some(x), Some(y)) if x <= y)
}

/// 委任の最後の工程成果物。ここまで確かめたら、委任は使い終わる。
/// 変更要求の作業では、そのストーリーを持つ変更要求（いちばん新しいもの）。まだ書いていなければ None（使い終わらない）。
pub fn final_bundle(s: &Spec, d: &Delegation) -> Option<String> {
    if d.cycle == CYCLE_CHANGE {
        return s.changes.iter().filter(|c| c.value.story == d.story).map(|c| c.value.id.clone()).max().map(|id| format!("change:{id}"));
    }
    Some("verify".into())
}

/// 委任を使い終えた日時（最後の工程成果物を、委任の後に確かめた記録の日時）。まだなら None。
pub fn used_at(s: &Spec, d: &Delegation) -> Option<String> {
    let fin = final_bundle(s, d)?;
    let rec = super::latest_record(&s.root, &fin)?;
    not_after(&d.at, &rec.at).then_some(rec.at)
}

/// 委任の状態。
#[derive(Debug, Clone, PartialEq)]
pub enum DelegationState {
    /// 委任の記録が無い（人が都度確かめる）
    None,
    /// 任されている（いちばん新しい委任の番号）
    Active(usize),
    /// 使い終わった（最後の工程成果物を確かめた日時）
    Used(usize, String),
    /// 人がやめた
    Revoked(usize),
}

/// 今の委任の状態（いちばん新しい委任で決める）。
pub fn delegation_state(s: &Spec) -> DelegationState {
    let Ok(ds) = load_delegations(&s.root) else { return DelegationState::None };
    let Some((i, d)) = ds.delegations.iter().enumerate().next_back() else { return DelegationState::None };
    if !d.revoked_at.is_empty() {
        return DelegationState::Revoked(i);
    }
    match used_at(s, d) {
        Some(at) => DelegationState::Used(i, at),
        None => DelegationState::Active(i),
    }
}

/// 任されている委任（あれば）。
pub fn active_delegation(s: &Spec) -> Option<Delegation> {
    let DelegationState::Active(i) = delegation_state(s) else { return None };
    load_delegations(&s.root).ok()?.delegations.into_iter().nth(i)
}

/// 合議の 1 票。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vote {
    /// 票を入れた AI の名前（例：advocate-1）
    pub panelist: String,
    /// advocate（賛成派）/ neutral（中立）/ skeptic（反対派）
    pub stance: String,
    /// approve / reject
    pub vote: String,
    pub reason: String,
    /// 気になったこと（賛成でも書いてよい）
    pub concerns: Vec<String>,
}

/// 判断票に残っている項目を、そのままでよいとする理由（合議が通ったときに、対処として残す）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelItem {
    /// 項目の鍵（規則:場所。sdh resolve で見られる）
    pub key: String,
    pub reason: String,
}

/// sdh panel --from で渡す、合議の結果（AI が書く）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelInput {
    pub votes: Vec<Vote>,
    pub items: Vec<PanelItem>,
}

/// 合議の記録（spec/panels/<工程成果物>.yaml）。sdh panel だけが書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Panel {
    pub format: String,
    pub bundle: String,
    pub story: String,
    /// 根拠にした委任の日時（委任を指す鍵）
    pub delegation: String,
    /// 同じ工程成果物で、何回目の合議か（通ると、次は 1 から）
    pub round: i64,
    /// approved / rejected
    pub result: String,
    pub at: String,
    pub tool_version: String,
    pub files: Vec<FileBlob>,
    pub votes: Vec<Vote>,
}

crate::yaml_struct!(Vote {
    panelist: String = "panelist",
    stance: String = "stance",
    vote: String = "vote",
    reason: String = "reason",
    concerns: Vec<String> = "concerns",
});
crate::yaml_struct!(PanelItem { key: String = "key", reason: String = "reason" });
crate::yaml_struct!(PanelInput { votes: Vec<Vote> = "votes", items: Vec<PanelItem> = "items" });
crate::yaml_struct!(Panel {
    format: String = "format",
    bundle: String = "bundle",
    story: String = "story",
    delegation: String = "delegation",
    round: i64 = "round",
    result: String = "result",
    at: String = "at",
    tool_version: String = "tool_version",
    files: Vec<FileBlob> = "files",
    votes: Vec<Vote> = "votes",
});

impl Panel {
    pub fn to_yaml(&self) -> Out {
        let vote = |v: &Vote| {
            let mut kv = vec![
                ("panelist".to_string(), Out::Str(v.panelist.clone())),
                ("stance".into(), Out::Str(v.stance.clone())),
                ("vote".into(), Out::Str(v.vote.clone())),
                ("reason".into(), Out::Str(v.reason.clone())),
            ];
            if !v.concerns.is_empty() {
                kv.push(("concerns".into(), Out::Seq(v.concerns.iter().map(|c| Out::Str(c.clone())).collect())));
            }
            Out::Map(kv)
        };
        Out::Map(vec![
            ("format".into(), Out::Str(self.format.clone())),
            ("bundle".into(), Out::Str(self.bundle.clone())),
            ("story".into(), Out::Str(self.story.clone())),
            ("delegation".into(), Out::Str(self.delegation.clone())),
            ("round".into(), Out::Int(self.round)),
            ("result".into(), Out::Str(self.result.clone())),
            ("at".into(), Out::Str(self.at.clone())),
            ("tool_version".into(), Out::Str(self.tool_version.clone())),
            ("files".into(), Out::Seq(self.files.iter().map(FileBlob::to_yaml).collect())),
            ("votes".into(), Out::Seq(self.votes.iter().map(vote).collect())),
        ])
    }

    /// 賛成の票の数。
    pub fn approvals(&self) -> usize {
        self.votes.iter().filter(|v| v.vote == VOTE_APPROVE).count()
    }
}

pub fn panel_path(bundle: &str) -> String {
    format!("{PANELS_DIR}/{}.yaml", bundle.replace(':', "-"))
}

pub fn load_panel(root: &Path, bundle: &str) -> Result<Option<Panel>, String> {
    let rel = panel_path(bundle);
    let b = match std::fs::read(join(root, &rel)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    crate::yaml::from_str(&String::from_utf8_lossy(&b)).map(Some).map_err(|e| format!("{rel} を読めません: {e}"))
}

pub fn save_panel(root: &Path, p: &Panel) -> Result<String, String> {
    let rel = panel_path(&p.bundle);
    let abs = join(root, &rel);
    if let Some(d) = abs.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&abs, crate::yaml::emit(&p.to_yaml())).map_err(|e| e.to_string())?;
    Ok(rel)
}

/// 票の形を確かめる：5 票、賛成派 2・中立 1・反対派 2、名前が重ならない、票は approve か reject、理由がある。
/// 賛成の票の数を返す。
pub fn validate_votes(votes: &[Vote]) -> Result<usize, String> {
    let want: usize = PANEL_MEMBERS.iter().map(|(_, n)| n).sum();
    if votes.len() != want {
        return Err(format!("票は {want} 票要ります（賛成派 2・中立 1・反対派 2）。今は {} 票です", votes.len()));
    }
    for (stance, n) in PANEL_MEMBERS {
        let got = votes.iter().filter(|v| v.stance == *stance).count();
        if got != *n {
            return Err(format!("立場 {stance} の票は {n} 票要ります（今は {got} 票）。立場は advocate（賛成派）・neutral（中立）・skeptic（反対派）です"));
        }
    }
    let mut names = std::collections::BTreeSet::new();
    for (i, v) in votes.iter().enumerate() {
        let at = format!("{} 票目", i + 1);
        if v.panelist.trim().is_empty() {
            return Err(format!("{at}：panelist（票を入れた AI の名前）が空です"));
        }
        if !names.insert(v.panelist.trim()) {
            return Err(format!("{at}：panelist {} が重なっています。1 体が 1 票です", v.panelist));
        }
        if v.vote != VOTE_APPROVE && v.vote != VOTE_REJECT {
            return Err(format!("{at}：vote は approve（賛成）か reject（反対）です"));
        }
        if v.reason.trim().is_empty() {
            return Err(format!("{at}：reason（票の理由）が空です"));
        }
    }
    Ok(votes.iter().filter(|v| v.vote == VOTE_APPROVE).count())
}

/// 過半数か。
pub fn majority(approvals: usize) -> bool {
    let all: usize = PANEL_MEMBERS.iter().map(|(_, n)| n).sum();
    approvals * 2 > all
}

/// 次の合議が何回目か（前の合議が同じ工程成果物で通らなかったら、続きの回）。
pub fn next_panel_round(root: &Path, bundle: &str) -> i64 {
    match load_panel(root, bundle) {
        Ok(Some(p)) if p.result == RESULT_REJECTED => p.round.max(1) + 1,
        _ => 1,
    }
}

/// AI の合議で書いた審査・承認の記録を確かめ直す（CI と sdh status で使う）。問題が無ければ空。
/// git は、委任をコミットした人を確かめるための git の操作（None なら確かめない）。
pub fn panel_record_problems(s: &Spec, rec: &Record, git: Option<&dyn Fn(&[&str]) -> Result<String, String>>) -> Vec<String> {
    let mut out = vec![];
    let bundle = &rec.bundle;
    let p = match load_panel(&s.root, bundle) {
        Ok(Some(p)) => p,
        Ok(None) => return vec![format!("AI の合議の記録（{}）がありません", panel_path(bundle))],
        Err(e) => return vec![e],
    };
    if p.format != PANEL_FORMAT || &p.bundle != bundle {
        out.push("AI の合議の記録の形（format・bundle）が、置き場所と合っていません".into());
    }
    if p.result != RESULT_APPROVED {
        out.push("AI の合議の記録が、通った（approved）ものではありません".into());
    }
    let mut rf = rec.files.clone();
    let mut pf = p.files.clone();
    rf.sort_by(|a, b| a.path.cmp(&b.path));
    pf.sort_by(|a, b| a.path.cmp(&b.path));
    if rf != pf {
        out.push("AI の合議で確かめた中身と、記録の中身が違います".into());
    }
    match validate_votes(&p.votes) {
        Ok(n) if majority(n) => {}
        Ok(n) => out.push(format!("賛成が {n} 票で、過半数になっていません")),
        Err(e) => out.push(format!("票の形が違います：{e}")),
    }
    let ds = match load_delegations(&s.root) {
        Ok(d) => d,
        Err(e) => {
            out.push(e);
            return out;
        }
    };
    let Some(d) = ds.delegations.iter().find(|d| d.at == p.delegation) else {
        out.push(format!("合議の根拠にした委任（{}）が、{DELEGATIONS_PATH} にありません", p.delegation));
        return out;
    };
    if d.story != p.story {
        out.push(format!("合議のストーリー（{}）と、委任のストーリー（{}）が違います", p.story, d.story));
    }
    if !not_after(&d.at, &rec.at) {
        out.push("委任より前の日時の記録です".into());
    }
    if !d.revoked_at.is_empty() && not_after(&d.revoked_at, &rec.at) {
        out.push(format!("委任は {} にやめられています。その後の記録です", d.revoked_at));
    }
    if let Some(fin) = final_bundle(s, d)
        && &fin != bundle
        && let Some(last) = super::latest_record(&s.root, &fin)
        && not_after(&d.at, &last.at)
        && !not_after(&rec.at, &last.at)
    {
        out.push(format!("委任は {fin} の確かめ（{}）で使い終わっています。その後の記録です", last.at));
    }
    if let Some(git) = git {
        // 委任を足したコミットの作者が、委任の by（任せた人）か。AI が委任を書き足していないことを確かめる
        match git(&["log", "--format=%ae", "-S", &d.at, "--", DELEGATIONS_PATH]) {
            Ok(log) => {
                let first = log.split('\n').map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("");
                if first.is_empty() {
                    out.push(format!("委任（{}）をコミットした履歴がありません", d.at));
                } else if !first.eq_ignore_ascii_case(&d.by) {
                    out.push(format!("委任（{}）の by（{}）と、委任をコミットした人（{first}）が違います", d.at, d.by));
                }
            }
            Err(e) => out.push(format!("git の履歴を読めません: {e}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(name: &str, stance: &str, vote: &str) -> Vote {
        Vote { panelist: name.into(), stance: stance.into(), vote: vote.into(), reason: "理由".into(), concerns: vec![] }
    }

    fn five(votes: [&str; 5]) -> Vec<Vote> {
        vec![
            v("advocate-1", STANCE_ADVOCATE, votes[0]),
            v("advocate-2", STANCE_ADVOCATE, votes[1]),
            v("neutral-1", STANCE_NEUTRAL, votes[2]),
            v("skeptic-1", STANCE_SKEPTIC, votes[3]),
            v("skeptic-2", STANCE_SKEPTIC, votes[4]),
        ]
    }

    // 賛成派 2・中立 1・反対派 2 の 5 票で、3 票以上の賛成なら通る。
    #[test]
    fn majority_of_five() {
        let n = validate_votes(&five(["approve", "approve", "approve", "reject", "reject"])).unwrap();
        assert_eq!(n, 3);
        assert!(majority(n));
        let n = validate_votes(&five(["approve", "approve", "reject", "reject", "reject"])).unwrap();
        assert!(!majority(n));
    }

    // 顔ぶれが違う票（反対派が 1 体だけなど）は、数えずに誤りにする。
    #[test]
    fn members_must_match() {
        let mut vs = five(["approve"; 5]);
        vs[4].stance = STANCE_ADVOCATE.into();
        let e = validate_votes(&vs).unwrap_err();
        assert!(e.contains("advocate"), "{e}");
        let mut vs = five(["approve"; 5]);
        vs[1].panelist = "advocate-1".into();
        assert!(validate_votes(&vs).unwrap_err().contains("重なって"));
        let mut vs = five(["approve"; 5]);
        vs[2].reason = " ".into();
        assert!(validate_votes(&vs).unwrap_err().contains("理由"));
        assert!(validate_votes(&five(["approve"; 5])[..4]).is_err());
    }

    #[test]
    fn time_order() {
        assert!(not_after("2026-12-20T10:00:00+09:00", "2026-12-20T10:00:00+09:00"));
        assert!(not_after("2026-12-20T01:00:00Z", "2026-12-20T10:30:00+09:00"));
        assert!(!not_after("2026-12-20T11:00:00+09:00", "2026-12-20T10:00:00+09:00"));
        assert!(!not_after("", "2026-12-20T10:00:00+09:00"));
    }
}

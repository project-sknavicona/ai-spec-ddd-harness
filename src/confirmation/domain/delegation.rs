//! 集約 Delegation：1 回の作業の審査・承認を、人が AI の合議に任せた記録（spec/delegations.yaml）。
//! 印（until）のある委任は、人が承諾するまで続く。印の無い委任を使い終わったかは、確認の記録の日時から毎回求める（INV-0609-ONE-CYCLE）。

use chrono::{DateTime, Duration, FixedOffset, SecondsFormat};

use super::panel::Panel;
use super::same_person::SamePerson;
use crate::foundation::domain::date::parse_rfc3339;
use crate::foundation::domain::yaml_write::YamlValue;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::spec::Spec;

const FORMAT: &str = "sdh/delegations@1";
/// 新しく作る・機能を足す作業。実装と検証を確認すると終わる。
const CYCLE_NEW: &str = "new";
/// 変更要求の作業。ストーリーの変更要求を確認すると終わる。
const CYCLE_CHANGE: &str = "change";
/// 人の承諾で終わる委任の印。
const UNTIL_COMPLETED: &str = "completed";
/// 期限の始まりから、AI の合議に使える日数（INV-0619-DEADLINE）。
pub const DEADLINE_DAYS: i64 = 14;

/// 承諾した確認 1 つ。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CompletedBundle {
    /// 工程成果物の名前
    pub bundle: String,
    /// 確認の記録の日時
    pub at: String,
}

/// 委任 1 件。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Delegation {
    /// 任せる作業のもとになったストーリーの ID
    pub story: String,
    /// `new` か `change`
    pub cycle: String,
    /// 任せた人
    pub by: String,
    pub at: String,
    /// 承諾で終わる委任なら `completed`。承諾を入れる前のバージョンで任せた委任では空
    pub until: String,
    /// 最後の工程成果物を初めて確認した日時。期限の始まり。まだなら空
    pub confirmed_at: String,
    /// 人が承諾した日時。まだなら空
    pub completed_at: String,
    /// 承諾した確認
    pub completed: Vec<CompletedBundle>,
    /// 人が途中でやめた日時。やめていなければ空
    pub revoked_at: String,
}

/// 委任の記録の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DelegationRecords {
    pub format: String,
    pub delegations: Vec<Delegation>,
}

crate::yaml_fields!(CompletedBundle { bundle: "bundle", at: "at" });
crate::yaml_fields!(Delegation {
    story: "story",
    cycle: "cycle",
    by: "by",
    at: "at",
    until: "until",
    confirmed_at: "confirmed_at",
    completed_at: "completed_at",
    completed: "completed",
    revoked_at: "revoked_at",
});
crate::yaml_fields!(DelegationRecords as "Delegations" { format: "format", delegations: "delegations" });

/// 委任の状態。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DelegationState {
    /// 委任の記録が無い。人が、そのつど確認する
    None,
    /// 任されている
    Active,
    /// 最後の工程成果物を確認し、人の承諾を待っている。期限の日時を持つ
    Awaiting(String),
    /// 承諾されないまま期限が過ぎた。期限の日時を持つ
    Expired(String),
    /// 人が承諾した。その日時を持つ
    Accepted(String),
    /// 印の無い委任を使い終わった。最後の工程成果物を確認した日時を持つ
    Used(String),
    /// 人がやめた
    Revoked,
}

/// a が b と同じか、b より前か。読めない日時があれば偽。
pub fn is_not_after(a: &str, b: &str) -> bool {
    matches!((parse_rfc3339(a), parse_rfc3339(b)), (Some(a), Some(b)) if a <= b)
}

impl Delegation {
    pub fn new(story: &str, is_change: bool, by: &str, at: &str) -> Delegation {
        let cycle = if is_change { CYCLE_CHANGE } else { CYCLE_NEW };
        Delegation { story: story.into(), cycle: cycle.into(), by: by.into(), at: at.into(), ..Delegation::default() }
    }

    /// 人の承諾で終わる印を付ける。
    pub fn until_completed(self) -> Delegation {
        Delegation { until: UNTIL_COMPLETED.into(), ..self }
    }

    /// 人の承諾で終わる委任か。
    pub fn is_until_completed(&self) -> bool {
        self.until == UNTIL_COMPLETED
    }

    pub fn is_change(&self) -> bool {
        self.cycle == CYCLE_CHANGE
    }

    /// 承諾したか、やめたか。
    pub fn is_ended(&self) -> bool {
        !self.completed_at.is_empty() || !self.revoked_at.is_empty()
    }

    /// 任せた人・ストーリー・種類が同じ、印のある委任か（INV-0621-SAME-WORK）。
    pub fn is_same_work(&self, other: &Delegation) -> bool {
        self.is_until_completed()
            && other.is_until_completed()
            && SamePerson::is(&self.by, &other.by)
            && self.story == other.story
            && self.is_change() == other.is_change()
    }

    /// 期限。始まりが無いか読めなければ None。
    fn deadline(&self) -> Option<DateTime<FixedOffset>> {
        parse_rfc3339(&self.confirmed_at)?.checked_add_signed(Duration::days(DEADLINE_DAYS))
    }

    /// 期限の日時の文。始まりを読めなければ、書いてあるまま。
    pub fn deadline_text(&self) -> String {
        self.deadline().map_or_else(|| self.confirmed_at.clone(), |at| at.to_rfc3339_opts(SecondsFormat::Secs, true))
    }

    /// 日時 at に、期限が過ぎているか。始まりが無ければ偽。始まりを読めなければ、過ぎたものとみなす。
    fn is_expired_at(&self, at: DateTime<FixedOffset>) -> bool {
        !self.confirmed_at.is_empty() && self.deadline().is_none_or(|deadline| at > deadline)
    }

    /// 日時 at に、合議の根拠にできたか。承諾待ちの間を含む。印の無い委任を確認で使い終わったかは調べない。
    pub fn is_usable_at(&self, at: &str) -> bool {
        self.problems_at(at).is_empty()
    }

    /// 日時 at に、合議の根拠にできなかった理由。印の無い委任を確認で使い終わったかは調べない。
    fn problems_at(&self, at: &str) -> Vec<String> {
        let mut problems = vec![];
        if !is_not_after(&self.at, at) {
            problems.push("委任より前の日時の記録です".into());
        }
        if self.is_until_completed() && !self.completed_at.is_empty() {
            // 承諾とやめたの両方があれば、承諾で終わったものとして扱う
            if !is_not_after(at, &self.completed_at) {
                problems.push(format!("委任は {} に承諾されています。承諾した後の記録です", self.completed_at));
            }
        } else if !self.revoked_at.is_empty() && is_not_after(&self.revoked_at, at) {
            problems.push(format!("委任は {} にやめられています。その後の記録です", self.revoked_at));
        }
        if self.is_until_completed() && parse_rfc3339(at).is_none_or(|at| self.is_expired_at(at)) {
            problems.push(format!("委任の期限（{}）が過ぎた後の記録です", self.deadline_text()));
        }
        problems
    }

    /// ストーリー story の作業で、日時 at に書いた bundle の記録の根拠として、この委任に足りないこと。
    /// confirmed_at は、工程成果物のいちばん新しい確認の記録の日時を返す。
    pub fn problems_as_ground(&self, spec: &Spec, story: &str, bundle: &str, at: &str, confirmed_at: &dyn Fn(&BundleName) -> Option<String>) -> Vec<String> {
        let mut problems = vec![];
        if self.story != story {
            problems.push(format!("合議のストーリー（{story}）と、委任のストーリー（{}）が違います", self.story));
        }
        problems.extend(self.problems_at(at));
        // 印のある委任は、最後の工程成果物を確認した後も、承諾か期限まで使える
        let last = self.last_bundle(spec).filter(|last| !self.is_until_completed() && last.to_string() != bundle);
        if let Some((last, ended)) = last.and_then(|last| confirmed_at(&last).map(|ended| (last, ended)))
            && is_not_after(&self.at, &ended)
            && !is_not_after(at, &ended)
        {
            problems.push(format!("委任は {last} の確認（{ended}）で使い終わっています。その後の記録です"));
        }
        problems
    }

    /// 最後の工程成果物。印の無い委任は、確認すると使い終わる。変更要求の作業で、ストーリーの変更要求がまだ無ければ None。
    pub fn last_bundle(&self, spec: &Spec) -> Option<BundleName> {
        if self.cycle != CYCLE_CHANGE {
            return Some(BundleName::of_stage(Stage::Verify));
        }
        // 0.9.19 と同じ動き：ID を文字列として比較する（spec/detail/FEAT-0024-COMPAT.md の「同じ動きにしたもの」）
        let own = spec.changes.iter().map(|c| &c.value).filter(|c| c.story == self.story);
        own.map(|c| c.id.as_str()).max().map(BundleName::of_change)
    }

    /// 確認すると期限が始まる工程成果物。変更要求の作業なら、ストーリーの変更要求のすべて。
    pub fn last_bundles(&self, spec: &Spec) -> Vec<BundleName> {
        if !self.is_change() {
            return vec![BundleName::of_stage(Stage::Verify)];
        }
        let own = spec.changes.iter().map(|c| &c.value).filter(|c| c.story == self.story && !c.id.is_empty());
        own.map(|c| BundleName::of_change(&c.id)).collect()
    }

    /// この委任を根拠に通った合議か。
    pub fn is_ground_of(&self, panel: &Panel) -> bool {
        panel.is_passed() && panel.delegation == self.at && panel.story == self.story
    }

    /// 印のある委任の期限の始まりが無ければ、この委任を根拠に通った合議の、いちばん古い日時を始まりにする。
    /// panels は、最後の工程成果物の合議の記録。
    pub fn fill_start(&mut self, panels: &[Panel]) {
        if self.is_until_completed() && self.confirmed_at.is_empty() {
            self.confirmed_at = earliest(panels.iter().filter(|panel| self.is_ground_of(panel)).map(|panel| panel.at.as_str())).unwrap_or_default().into();
        }
    }

    /// 委任の状態。now は今の時刻、confirmed_at は、工程成果物のいちばん新しい確認の記録の日時を返す。
    pub fn state(&self, spec: &Spec, now: DateTime<FixedOffset>, confirmed_at: &dyn Fn(&BundleName) -> Option<String>) -> DelegationState {
        if let Some(ended) = self.ended_state() {
            return ended;
        }
        if self.is_until_completed() {
            return match self.confirmed_at.as_str() {
                "" => DelegationState::Active,
                _ if self.is_expired_at(now) => DelegationState::Expired(self.deadline_text()),
                _ => DelegationState::Awaiting(self.deadline_text()),
            };
        }
        let confirmed = self.last_bundle(spec).and_then(|bundle| confirmed_at(&bundle));
        confirmed.filter(|at| is_not_after(&self.at, at)).map_or(DelegationState::Active, DelegationState::Used)
    }

    /// 承諾したか、やめた委任の状態。どちらもしていなければ None。両方あれば承諾とする。
    pub fn ended_state(&self) -> Option<DelegationState> {
        if self.is_until_completed() && !self.completed_at.is_empty() {
            return Some(DelegationState::Accepted(self.completed_at.clone()));
        }
        (!self.revoked_at.is_empty()).then_some(DelegationState::Revoked)
    }

    fn to_yaml(&self) -> YamlValue {
        let mut items: Vec<(&str, YamlValue)> =
            vec![("story", self.story.as_str().into()), ("cycle", self.cycle.as_str().into()), ("by", self.by.as_str().into()), ("at", self.at.as_str().into())];
        let mut push = |name, value: &str| {
            if !value.is_empty() {
                items.push((name, value.into()));
            }
        };
        push("until", &self.until);
        push("confirmed_at", &self.confirmed_at);
        push("completed_at", &self.completed_at);
        if !self.completed.is_empty() {
            let one = |c: &CompletedBundle| YamlValue::map([("bundle", c.bundle.as_str().into()), ("at", c.at.as_str().into())]);
            items.push(("completed", YamlValue::Seq(self.completed.iter().map(one).collect())));
        }
        if !self.revoked_at.is_empty() {
            items.push(("revoked_at", self.revoked_at.as_str().into()));
        }
        YamlValue::map(items)
    }
}

/// いちばん古い日時。空と読めないものは除く。同じ時刻なら先のもの。
pub fn earliest<'a>(all: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    all.into_iter().filter_map(|at| parse_rfc3339(at).map(|time| (time, at))).min_by_key(|(time, _)| *time).map(|(_, at)| at)
}

/// 同じ作業の、まだ終わっていない委任。
#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    /// 記録の順。1 件以上ある
    delegations: Vec<Delegation>,
}

impl Work {
    /// いちばん新しい委任。
    pub fn newest(&self) -> &Delegation {
        &self.delegations[self.delegations.len() - 1]
    }

    /// いちばん古い委任。
    pub fn oldest(&self) -> &Delegation {
        &self.delegations[0]
    }

    pub fn story(&self) -> &str {
        &self.newest().story
    }

    pub fn is_by(&self, who: &str) -> bool {
        SamePerson::is(&self.newest().by, who)
    }

    /// 期限の始まりのある委任が 1 件でもあり、承諾を待っているか。期限が過ぎたものを含む。
    pub fn is_completion_pending(&self) -> bool {
        self.delegations.iter().any(|d| !d.confirmed_at.is_empty())
    }
}

/// 終わっていない、承諾で終わる作業を、ある人から見て分けたもの。どれも新しい順。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorksByPerson {
    /// その人が任せた、承諾を待っている作業。先頭が、次に承諾するもの
    pub own: Vec<Work>,
    /// ほかの人の承諾を待っている作業
    pub others: Vec<Work>,
    /// その人が任せたままで、より新しい別の作業の委任があるために、合議に使えない作業
    pub left_behind: Vec<Work>,
}

impl DelegationRecords {
    /// いちばん新しい委任。使えるかは、これだけで決める。
    pub fn latest(&self) -> Option<&Delegation> {
        self.delegations.last()
    }

    /// いちばん新しい委任の状態。渡す値は [`Delegation::state`] と同じ。
    pub fn state(&self, spec: &Spec, now: DateTime<FixedOffset>, confirmed_at: &dyn Fn(&BundleName) -> Option<String>) -> DelegationState {
        self.latest().map_or(DelegationState::None, |delegation| delegation.state(spec, now, confirmed_at))
    }

    /// 印のある、まだ終わっていない作業。いちばん新しい委任の新しい順。
    pub fn unfinished_works(&self) -> Vec<Work> {
        let mut works: Vec<Work> = vec![];
        for delegation in self.delegations.iter().rev().filter(|d| d.is_until_completed() && !d.is_ended()) {
            match works.iter_mut().find(|work| work.newest().is_same_work(delegation)) {
                Some(work) => work.delegations.insert(0, delegation.clone()),
                None => works.push(Work { delegations: vec![delegation.clone()] }),
            }
        }
        works
    }

    /// 承諾を待っている作業。期限が過ぎたものを含む。新しい順。
    pub fn completion_pending_works(&self) -> Vec<Work> {
        self.unfinished_works().into_iter().filter(Work::is_completion_pending).collect()
    }

    /// 終わっていない作業を、who から見て分ける。who が空なら、どれもほかの人のものとする。
    pub fn works_for(&self, who: &str) -> WorksByPerson {
        let is_own = |work: &Work| !who.is_empty() && work.is_by(who);
        let is_behind = |work: &Work| work.newest().confirmed_at.is_empty() && self.latest().is_some_and(|latest| !latest.is_same_work(work.newest()));
        let (own, others) = self.completion_pending_works().into_iter().partition(is_own);
        WorksByPerson { own, others, left_behind: self.unfinished_works().into_iter().filter(|work| is_own(work) && is_behind(work)).collect() }
    }

    /// who が「やめる」と指示したときの対象。state は、いちばん新しい委任の状態。
    /// いちばん新しい委任が任されていれば、だれのものでもそれ。そうでなければ、who の終わっていない作業の、いちばん新しい委任。
    pub fn to_revoke(&self, who: &str, state: &DelegationState) -> Option<Delegation> {
        if *state == DelegationState::Active {
            return self.latest().cloned();
        }
        self.unfinished_works().into_iter().find(|work| work.is_by(who)).map(|work| work.newest().clone())
    }

    /// 委任と同じ作業の、まだ終わっていない委任のすべて。印の無い委任なら、その 1 件だけ。
    fn unfinished_with<'a>(&'a mut self, of: &'a Delegation) -> impl Iterator<Item = &'a mut Delegation> {
        let is_target = move |d: &Delegation| if of.is_until_completed() { d.is_same_work(of) } else { d == of };
        self.delegations.iter_mut().filter(move |d| !d.is_ended() && is_target(d))
    }

    /// 委任 of の作業をやめる。
    pub fn revoke(&mut self, of: &Delegation, at: &str) {
        self.unfinished_with(of).for_each(|d| d.revoked_at = at.into());
    }

    /// 委任 of の作業を承諾する。
    pub fn complete(&mut self, of: &Delegation, at: &str, completed: &[CompletedBundle]) {
        for delegation in self.unfinished_with(of) {
            delegation.completed_at = at.into();
            delegation.completed = completed.to_vec();
        }
    }

    /// 日時 at に bundle を確認したので、いちばん新しい委任が任されていて、期限がまだ始まっていなければ始める。
    pub fn start_deadline(&mut self, spec: &Spec, bundle: &BundleName, at: &str) {
        if let Some(latest) = self.delegations.last_mut()
            && latest.is_until_completed()
            && !latest.is_ended()
            && latest.confirmed_at.is_empty()
            && latest.last_bundles(spec).contains(bundle)
        {
            latest.confirmed_at = at.into();
        }
    }

    /// ストーリー story の作業を、日時 at に任せた委任。並行する作業を合わせると、日時だけでは 1 件に決まらない。
    pub fn made_for(&self, story: &str, at: &str) -> Option<&Delegation> {
        self.delegations.iter().find(|d| d.story == story && d.at == at)
    }

    /// 日時 at にした委任。
    pub fn made_at(&self, at: &str) -> Option<&Delegation> {
        self.delegations.iter().find(|d| d.at == at)
    }

    pub fn add(&mut self, delegation: Delegation) {
        self.delegations.push(delegation);
    }

    /// 日時 at 以前で、いちばん新しい委任をした人。
    pub fn owner_at(&self, at: &str) -> Option<&str> {
        self.delegations.iter().rev().find(|d| is_not_after(&d.at, at)).map(|d| d.by.as_str())
    }

    /// 書き出す形。format は、読んだ値によらず、今の版を書く。
    pub fn to_yaml(&self) -> YamlValue {
        YamlValue::map([("format", FORMAT.into()), ("delegations", YamlValue::Seq(self.delegations.iter().map(Delegation::to_yaml).collect()))])
    }
}

//! 集約 Delegation：1 回の作業の審査・承認を、人が AI の合議に任せた記録（spec/delegations.yaml）。
//! 使い終わったかは保存せず、確認の記録の日時から毎回求める（INV-0609-ONE-CYCLE）。

use crate::foundation::domain::date::parse_rfc3339;
use crate::foundation::domain::yaml_write::YamlValue;
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::spec::Spec;

const FORMAT: &str = "sdh/delegations@1";
/// 新しく作る・機能を足す作業。実装と検証を確認すると終わる。
const CYCLE_NEW: &str = "new";
/// 変更要求の作業。ストーリーの変更要求を確認すると終わる。
const CYCLE_CHANGE: &str = "change";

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
    /// 人が途中でやめた日時。やめていなければ空
    pub revoked_at: String,
}

/// 委任の記録の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DelegationRecords {
    pub format: String,
    pub delegations: Vec<Delegation>,
}

crate::yaml_fields!(Delegation { story: "story", cycle: "cycle", by: "by", at: "at", revoked_at: "revoked_at" });
crate::yaml_fields!(DelegationRecords as "Delegations" { format: "format", delegations: "delegations" });

/// 委任の状態。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DelegationState {
    /// 委任の記録が無い。人が、そのつど確認する
    None,
    /// 任されている
    Active,
    /// 使い終わった。最後の工程成果物を確認した日時を持つ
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
        Delegation { story: story.into(), cycle: cycle.into(), by: by.into(), at: at.into(), revoked_at: String::new() }
    }

    /// 日時 at に、任されていたか。確認で使い終わったかは調べない。
    pub fn is_active_at(&self, at: &str) -> bool {
        is_not_after(&self.at, at) && !self.is_revoked_by(at)
    }

    /// 日時 at までに、人がやめていたか。
    fn is_revoked_by(&self, at: &str) -> bool {
        !self.revoked_at.is_empty() && is_not_after(&self.revoked_at, at)
    }

    /// ストーリー story の作業で、日時 at に書いた bundle の記録の根拠として、この委任に足りないこと。
    /// confirmed_at は、工程成果物のいちばん新しい確認の記録の日時を返す。
    pub fn problems_as_ground(&self, spec: &Spec, story: &str, bundle: &str, at: &str, confirmed_at: &dyn Fn(&BundleName) -> Option<String>) -> Vec<String> {
        let mut problems = vec![];
        if self.story != story {
            problems.push(format!("合議のストーリー（{story}）と、委任のストーリー（{}）が違います", self.story));
        }
        if !is_not_after(&self.at, at) {
            problems.push("委任より前の日時の記録です".into());
        }
        if self.is_revoked_by(at) {
            problems.push(format!("委任は {} にやめられています。その後の記録です", self.revoked_at));
        }
        let last = self.last_bundle(spec).filter(|last| last.to_string() != bundle);
        if let Some((last, ended)) = last.and_then(|last| confirmed_at(&last).map(|ended| (last, ended)))
            && is_not_after(&self.at, &ended)
            && !is_not_after(at, &ended)
        {
            problems.push(format!("委任は {last} の確認（{ended}）で使い終わっています。その後の記録です"));
        }
        problems
    }

    /// 確認すると委任を使い終わる工程成果物。変更要求の作業で、ストーリーの変更要求がまだ無ければ None。
    pub fn last_bundle(&self, spec: &Spec) -> Option<BundleName> {
        if self.cycle != CYCLE_CHANGE {
            return Some(BundleName::of_stage(Stage::Verify));
        }
        // 0.9.19 と同じ動き：ID を文字列として比較する（spec/detail/FEAT-0024-COMPAT.md の「同じ動きにしたもの」）
        let own = spec.changes.iter().map(|c| &c.value).filter(|c| c.story == self.story);
        own.map(|c| c.id.as_str()).max().map(BundleName::of_change)
    }

    fn to_yaml(&self) -> YamlValue {
        let mut items: Vec<(&str, YamlValue)> =
            vec![("story", self.story.as_str().into()), ("cycle", self.cycle.as_str().into()), ("by", self.by.as_str().into()), ("at", self.at.as_str().into())];
        if !self.revoked_at.is_empty() {
            items.push(("revoked_at", self.revoked_at.as_str().into()));
        }
        YamlValue::map(items)
    }
}

impl DelegationRecords {
    /// いちばん新しい委任。使えるかは、これだけで決める。
    pub fn latest(&self) -> Option<&Delegation> {
        self.delegations.last()
    }

    /// 委任の状態。confirmed_at は、工程成果物のいちばん新しい確認の記録の日時を返す。
    pub fn state(&self, spec: &Spec, confirmed_at: &dyn Fn(&BundleName) -> Option<String>) -> DelegationState {
        let Some(delegation) = self.latest() else { return DelegationState::None };
        if !delegation.revoked_at.is_empty() {
            return DelegationState::Revoked;
        }
        let confirmed = delegation.last_bundle(spec).and_then(|bundle| confirmed_at(&bundle));
        match confirmed.filter(|at| is_not_after(&delegation.at, at)) {
            Some(at) => DelegationState::Used(at),
            None => DelegationState::Active,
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

    /// いちばん新しい委任をやめる。
    pub fn revoke_latest(&mut self, at: &str) {
        if let Some(delegation) = self.delegations.last_mut() {
            delegation.revoked_at = at.into();
        }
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

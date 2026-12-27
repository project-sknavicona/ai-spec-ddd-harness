//! 環境契約の状態：環境契約と環境の組ごとに、記録と今日の日付から 1 つに決める（POL-0506-ENV-STATE・POL-0507-ENV-METHOD）。

use chrono::NaiveDate;

use crate::attestation::domain::environment_record::{EnvironmentRecord, EnvironmentRecords, RecordedContract, RecordedResult, path_of};
use crate::foundation::domain::date::parse_rfc3339;
use crate::specification::domain::environment::{BY_MANUAL, BY_NONE, BY_RUNTIME, BY_TEST, BY_VERSION, EnvironmentContract, method_label, same_statement};
use crate::specification::domain::field::Field;
use crate::specification::domain::spec::Spec;

/// 記録の日付が今日より後でも、有効とする日数。タイムゾーンの違いで 1 日ずれるため。
const DAYS_AHEAD: i64 = 1;

/// 前提の状態。並びは、調べる順。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssumptionState {
    /// 確認していない
    Unconfirmed,
    /// 前提が書き換わった
    Changed,
    /// 崩れている
    Broken,
    /// 日数が過ぎた
    Expired,
    /// バージョンが違う
    VersionDiffers,
    /// 成り立っている
    Held,
}

impl AssumptionState {
    /// JSON に出す名前。
    pub fn name(self) -> &'static str {
        match self {
            AssumptionState::Unconfirmed => "unconfirmed",
            AssumptionState::Changed => "changed",
            AssumptionState::Broken => "broken",
            AssumptionState::Expired => "expired",
            AssumptionState::VersionDiffers => "version_differs",
            AssumptionState::Held => "held",
        }
    }

    /// 人が読む呼び名。
    pub fn label(self) -> &'static str {
        match self {
            AssumptionState::Unconfirmed => "確認していない",
            AssumptionState::Changed => "前提が書き換わった",
            AssumptionState::Broken => "崩れている",
            AssumptionState::Expired => "日数が過ぎた",
            AssumptionState::VersionDiffers => "バージョンが違う",
            AssumptionState::Held => "成り立っている",
        }
    }
}

/// 環境契約 1 件の、環境 1 つでの状態。
#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentState {
    pub contract: EnvironmentContract,
    pub environment: String,
    pub state: AssumptionState,
    /// 状態の理由。成り立っているときと、今の手段の結果で崩れているときは空
    pub reason: String,
    /// fail になったテストの名前
    pub failed: Vec<String>,
    /// 確認した時刻。使った結果のうち、いちばん古いもの。崩れているときは、fail のうちでいちばん古いもの。無ければ空
    pub checked_at: String,
    /// 確認した環境のバージョン。無ければ空
    pub version: String,
    pub max_age_days: i64,
    /// 今日の日付が無いので、結果が古いかを確認していないか
    pub age_unchecked: bool,
}

/// すべての環境契約と環境の組の状態。環境契約を書いた順、環境を書いた順。
pub fn environment_states(spec: &Spec, records: &EnvironmentRecords, today: Option<&str>) -> Vec<EnvironmentState> {
    let Some(field) = spec.field.as_ref().map(|f| &f.value) else { return vec![] };
    let pairs = spec.environment_contracts().iter().flat_map(|c| c.environments.iter().map(move |environment| (c, environment)));
    pairs.map(|(contract, environment)| Checking { field, contract, environment, today }.state(records.get(environment))).collect()
}

/// 1 つの組を調べるのに使う値。
struct Checking<'a> {
    field: &'a Field,
    contract: &'a EnvironmentContract,
    environment: &'a str,
    today: Option<&'a str>,
}

impl Checking<'_> {
    fn state(&self, record: Option<&Result<EnvironmentRecord, String>>) -> EnvironmentState {
        let record = match record {
            Some(Err(reason)) => {
                let path = path_of(self.environment);
                let reason = format!("環境の記録 {path} を読めない：{reason}。前に崩れていると分かった結果が隠れているおそれがある");
                return self.decided(AssumptionState::Unconfirmed, reason);
            }
            Some(Ok(record)) => record.contract(&self.contract.id),
            None => None,
        };
        let Some((recorded, used)) = record.map(|r| (r, self.usable(r))).filter(|(_, used)| !used.is_empty()) else {
            return self.decided(AssumptionState::Unconfirmed, self.unconfirmed_reason());
        };
        let failed: Vec<&RecordedResult> = used.iter().copied().filter(|r| r.is_failed()).collect();
        let oldest = oldest(if failed.is_empty() { &used } else { &failed });
        let newest = used.iter().max_by_key(|r| parse_rfc3339(&r.at)).map_or("", |r| &r.at);
        let (state, reason) = self.confirmed(recorded, &failed, oldest, newest);
        EnvironmentState {
            // 書き換わる前の文の fail は、今の前提の失敗ではない
            failed: if state == AssumptionState::Broken { failed.iter().filter(|r| !r.test.is_empty()).map(|r| r.test.clone()).collect() } else { vec![] },
            checked_at: oldest.to_string(),
            version: recorded.version.clone(),
            age_unchecked: self.today.is_none() && matches!(state, AssumptionState::Held | AssumptionState::VersionDiffers),
            ..self.decided(state, reason)
        }
    }

    fn decided(&self, state: AssumptionState, reason: String) -> EnvironmentState {
        EnvironmentState {
            contract: self.contract.clone(),
            environment: self.environment.to_string(),
            state,
            reason,
            failed: vec![],
            checked_at: String::new(),
            version: String::new(),
            max_age_days: self.contract.max_age_days(self.field),
            age_unchecked: false,
        }
    }

    /// 状態を決めるのに使う結果：今の検証の手段の結果と、ほかの手段の fail。
    fn usable<'r>(&self, recorded: &'r RecordedContract) -> Vec<&'r RecordedResult> {
        recorded.results.iter().filter(|r| r.is_failed() || r.method == self.contract.method()).collect()
    }

    /// 使える結果があるときの状態と、その理由。
    fn confirmed(&self, recorded: &RecordedContract, failed: &[&RecordedResult], oldest: &str, newest: &str) -> (AssumptionState, String) {
        if !same_statement(&recorded.statement, &self.contract.statement) {
            return (AssumptionState::Changed, "確認した後に、前提の文が書き換わった".into());
        }
        if !failed.is_empty() {
            let other = failed.iter().find(|r| r.method != self.contract.method());
            let reason = other.map(|r| format!("今と違う検証の手段（{}）の fail が残っている", method_label(&r.method)));
            return (AssumptionState::Broken, reason.unwrap_or_default());
        }
        // 日付が先すぎる結果は、ほかの結果が新しくても使わない
        if let Some(reason) = self.expired(oldest).or_else(|| self.expired(newest)) {
            return (AssumptionState::Expired, reason);
        }
        if self.contract.method() == BY_VERSION && recorded.version != self.contract.version {
            let reason = format!("バージョンが、前提の {} ではなく {} である", self.contract.version, recorded.version);
            return (AssumptionState::VersionDiffers, reason);
        }
        (AssumptionState::Held, String::new())
    }

    /// 結果が古いか、日付が先すぎるときの理由。日数は、記録の時刻に書いてある日付から数える。
    fn expired(&self, at: &str) -> Option<String> {
        let today = self.today?;
        let checked = parse_rfc3339(at)?.date_naive();
        let age = NaiveDate::parse_from_str(today, "%Y-%m-%d").ok()?.signed_duration_since(checked).num_days();
        let limit = self.contract.max_age_days(self.field);
        if age > limit {
            Some(format!("確認した日（{checked}）から {limit} 日を過ぎた"))
        } else if age < -DAYS_AHEAD {
            Some(format!("記録の日付（{checked}）が、今日（{today}）より先である。確認した環境の時計を調べる"))
        } else {
            None
        }
    }

    fn unconfirmed_reason(&self) -> String {
        let verify = self.contract.verify.as_ref();
        match self.contract.method() {
            BY_TEST | BY_MANUAL | BY_VERSION => format!("確認した結果が無い（sdh env attest --environment {} で残す）", self.environment),
            BY_RUNTIME => format!("実行時にシステムが調べて通知する：{}", verify.map_or("", |v| &v.notice)),
            BY_NONE => format!("確認する手段が無い：{}", verify.map_or("", |v| &v.reason)),
            _ => "検証の手段（verify）が書かれていない".into(),
        }
    }
}

/// いちばん古い結果の時刻。タイムゾーンの違いを直して比較する。
fn oldest<'r>(results: &[&'r RecordedResult]) -> &'r str {
    results.iter().min_by_key(|r| parse_rfc3339(&r.at)).map_or("", |r| &r.at)
}

//! 方針 CiRecords（POL-0603-CI-RECORDS）のうち、委任の履歴の検査：委任と承諾をコミットしたのが任せた人か、任せた人・種類・印が書き換えられていないか、期限の始まりが消えたか後ろへ変わっていないか。
//! 今の時刻は使わず、記録の日時どうしを比べる。

use std::collections::BTreeMap;

use super::ci_records::CiRecords;
use crate::confirmation::domain::ci_record::CiProblem;
use crate::confirmation::domain::delegation::{Delegation, DelegationRecords, earliest, is_not_after};
use crate::confirmation::domain::panel::Panel;
use crate::confirmation::domain::same_person::SamePerson;
use crate::foundation::domain::yaml_decode::{FromNode, from_str};
use crate::specification::domain::bundle::BundleName;
use crate::specification::domain::record_place::{DELEGATIONS_FILE, PANELS_DIR};

/// あるコミットの時点の記録。
struct Version<T> {
    commit: String,
    /// コミットの作者のメールアドレス
    author: String,
    record: T,
}

/// 委任の日時の項目：名前・示し方・値の取り出し方。
type DateField = (&'static str, &'static str, fn(&Delegation) -> &str);

const DATE_FIELDS: [DateField; 3] =
    [("confirmed_at", "期限の始まり", |d| &d.confirmed_at), ("completed_at", "承諾した日時", |d| &d.completed_at), ("revoked_at", "やめた日時", |d| &d.revoked_at)];

impl CiRecords<'_> {
    /// 範囲の中で委任か合議の記録が変わっていれば、承諾で終わる委任のすべてを、履歴と比べたときの誤り。
    pub(super) fn delegation_problems(&self) -> Vec<CiProblem> {
        let found = self.is_delegation_changed().and_then(|changed| if changed { self.compare_delegations() } else { Ok(vec![]) });
        let messages = found.unwrap_or_else(|reason| vec![reason]);
        messages.into_iter().map(|message| CiProblem { file: DELEGATIONS_FILE.into(), message }).collect()
    }

    fn is_delegation_changed(&self) -> Result<bool, String> {
        let log = (self.git)(&["log", "-c", "--full-history", "--format=", "--name-only", &self.range(), "--", DELEGATIONS_FILE, PANELS_DIR]);
        Ok(!log.map_err(|e| format!("git の履歴を読めません: {e}"))?.trim().is_empty())
    }

    fn compare_delegations(&self) -> Result<Vec<String>, String> {
        let current = self.project.records.delegations()?;
        let history: Vec<Version<DelegationRecords>> = self.versions(DELEGATIONS_FILE, "until: completed")?;
        let mut marked: Vec<&Delegation> = vec![];
        for delegation in current.delegations.iter().chain(history.iter().flat_map(|version| &version.record.delegations)) {
            let is_new = !marked.iter().any(|d| d.story == delegation.story && d.at == delegation.at);
            if delegation.is_until_completed() && is_new {
                marked.push(delegation);
            }
        }
        let mut panels = BTreeMap::new();
        let mut problems = vec![];
        for delegation in marked {
            let past: Vec<Version<&Delegation>> = history.iter().filter_map(|version| version.of(delegation)).collect();
            let label = format!("委任（ストーリー {}・{}）", delegation.story, delegation.at);
            let Some(now) = current.made_for(&delegation.story, &delegation.at) else {
                problems.push(format!("{label}が削除されています。承諾で終わる委任は、終わった後も残します"));
                continue;
            };
            let found = origin_problems(now, &past).into_iter().chain(completer_problem(now, &past));
            let found = found.chain(DATE_FIELDS.iter().filter_map(|field| moved_problem(now, &past, field))).chain(self.start_problem(now, &mut panels)?);
            problems.extend(found.map(|problem| format!("{label}の{problem}")));
        }
        Ok(problems)
    }

    /// ファイルの、範囲の先端までのすべての版。古い順。削除したコミットは除く。
    /// 読めない版は飛ばすが、needed を含んでいれば、調べ漏れになるので誤りにする。
    fn versions<T: FromNode + Default>(&self, file: &str, needed: &str) -> Result<Vec<Version<T>>, String> {
        // full-history：マージで選ばれなかった側のコミットも調べる
        let log = (self.git)(&["log", "--full-history", "--topo-order", "--reverse", "--format=%H %ae", self.head, "--", file]);
        let mut versions = vec![];
        for line in log.map_err(|e| format!("git の履歴を読めません: {e}"))?.lines() {
            let (commit, author) = line.split_once(' ').unwrap_or((line, ""));
            let Ok(text) = (self.git)(&["show", &format!("{commit}:./{file}")]) else { continue };
            match from_str::<T>(&text) {
                Ok(record) => versions.push(Version { commit: commit.into(), author: author.into(), record }),
                Err(reason) if text.contains(needed) => return Err(format!("{commit} の {file} を読めないので、委任の履歴を確かめられません: {reason}")),
                Err(_) => {}
            }
        }
        Ok(versions)
    }

    /// 期限の始まりが、委任を根拠に通った最後の工程成果物の合議より遅いか無い誤り。今の承認が人のものでも調べる。
    fn start_problem(&self, now: &Delegation, panels: &mut BTreeMap<String, Vec<Panel>>) -> Result<Option<String>, String> {
        let mut passed: Vec<String> = vec![];
        for bundle in now.last_bundles(&self.project.loaded.spec) {
            let file = bundle.record_file(PANELS_DIR);
            if !panels.contains_key(&file) {
                panels.insert(file.clone(), self.panels_of(&bundle, &file)?);
            }
            passed.extend(panels[&file].iter().filter(|panel| now.is_ground_of(panel)).map(|panel| panel.at.clone()));
        }
        let Some(first) = earliest(passed.iter().map(String::as_str)) else { return Ok(None) };
        Ok(if now.confirmed_at.is_empty() {
            Some(format!("期限の始まり（confirmed_at）がありません。この委任を根拠に合議が通った日時（{first}）を書いてください"))
        } else if !is_not_after(&now.confirmed_at, first) {
            Some(format!("期限の始まり（confirmed_at：{}）が、この委任を根拠に合議が初めて通った日時（{first}）より遅くなっています", now.confirmed_at))
        } else {
            None
        })
    }

    /// 工程成果物の合議の記録の、今と履歴のすべて。
    fn panels_of(&self, bundle: &BundleName, file: &str) -> Result<Vec<Panel>, String> {
        let past = self.versions::<Panel>(file, "result: approved")?.into_iter().map(|version| version.record);
        Ok(past.chain(self.project.records.panel(bundle).ok().flatten()).collect())
    }
}

impl Version<DelegationRecords> {
    /// この版にある、同じ委任（ストーリーと日時が同じもの）。
    fn of(&self, delegation: &Delegation) -> Option<Version<&Delegation>> {
        let record = self.record.made_for(&delegation.story, &delegation.at)?;
        Some(Version { commit: self.commit.clone(), author: self.author.clone(), record })
    }
}

/// 委任を最初にコミットした人が任せた人と違うか、任せた人・種類・印が最初のコミットから変わった誤り。
fn origin_problems(now: &Delegation, past: &[Version<&Delegation>]) -> Vec<String> {
    let Some(first) = past.first() else { return vec![] };
    let mut problems = vec![];
    if !SamePerson::wrote(&first.author, &first.record.by) {
        problems.push(format!("記録を、任せた人（{}）と違う人（{}）が最初にコミットしています", first.record.by, first.author));
    }
    let fields = [
        ("任せた人（by）", SamePerson::is(&first.record.by, &now.by)),
        ("種類（cycle）", first.record.cycle == now.cycle),
        ("印（until）", first.record.until == now.until),
    ];
    let changed = fields.into_iter().filter(|(_, is_same)| !is_same);
    problems.extend(changed.map(|(name, _)| format!("{name}が、最初のコミット（{}）と違います", first.commit)));
    problems
}

/// 承諾を最初にコミットした人が、任せた人と違う誤り。履歴にある承諾の日時ごとに調べる。
fn completer_problem(now: &Delegation, past: &[Version<&Delegation>]) -> Option<String> {
    let mut seen = vec![];
    past.iter().filter(|version| !version.record.completed_at.is_empty()).find_map(|version| {
        let is_first = !seen.contains(&&version.record.completed_at);
        seen.push(&version.record.completed_at);
        (is_first && !SamePerson::wrote(&version.author, &now.by))
            .then(|| format!("承諾（completed_at）を、任せた人（{}）と違う人（{}）がコミットしています", now.by, version.author))
    })
}

/// 日時が、履歴にあるいちばん古い日時より後ろへ変わったか、消えた誤り。
fn moved_problem(now: &Delegation, past: &[Version<&Delegation>], (name, shown, of): &DateField) -> Option<String> {
    let first = earliest(past.iter().map(|version| of(version.record)))?;
    let current = of(now);
    if current.is_empty() {
        return Some(format!("{shown}（{name}）が消えています。履歴では {first} です"));
    }
    (!is_not_after(current, first)).then(|| format!("{shown}（{name}：{current}）が、履歴にある日時（{first}）より遅くなっています"))
}

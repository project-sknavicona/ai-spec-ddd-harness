//! 方針 RecordMerge：git のマージで両側が変えた確認の記録を、決まった 1 つの内容に合わせる（POL-0605-RECORD-MERGE）。
//! 自分の側（HEAD）・相手の側（MERGE_HEAD）・分かれる前の 3 つだけから決める。作業フォルダーの内容は使わない。

use std::collections::{BTreeMap, BTreeSet};

use super::delegation::{Delegation, DelegationRecords, earliest};
use super::panel::Panel;
use super::principle::merged_entries;
use super::resolution::ResolutionRecords;
use super::restart::RestartRecords;
use super::risk::{AcceptedRisk, RiskRecords};
use super::signoff::{Signoff, record_file, sorted_by_path};
use super::waiver::{Waiver, WaiverRecords};
use crate::foundation::domain::date::parse_rfc3339;
use crate::foundation::domain::digest::blob_id;
use crate::foundation::domain::yaml_decode::{FromNode, from_str};
use crate::foundation::domain::yaml_write::{YamlValue, emit};
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::verdict::domain::confirmed::SignoffKind;
use crate::specification::domain::record_place::{
    ACCEPTANCES_FILE, APPROVALS_DIR, DELEGATIONS_FILE, EXAMINATIONS_DIR, PANELS_DIR, RESTARTS_FILE, REVIEWS_DIR, RISKS_FILE, is_record_file,
};

/// 工程成果物ごとに、まとめて片側にそろえる記録のフォルダー。
const GROUP_DIRS: [&str; 4] = [EXAMINATIONS_DIR, APPROVALS_DIR, PANELS_DIR, REVIEWS_DIR];

/// ブロブ ID から中身を読む関数。
pub type ReadBlob<'a> = dyn Fn(&str) -> Result<Vec<u8>, String> + 'a;

/// 3 つの時点の値。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sides<T> {
    pub ours: T,
    pub theirs: T,
    pub base: T,
}

/// 3 つの時点のブロブ ID。その時点にファイルが無ければ None。
type Blobs = Sides<Option<String>>;

/// 決め方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeSource {
    Ours,
    Theirs,
    Both,
}

impl MergeSource {
    pub fn text(self) -> &'static str {
        match self {
            MergeSource::Ours => "自分の側",
            MergeSource::Theirs => "相手の側",
            MergeSource::Both => "両方を合わせた",
        }
    }
}

/// 決まった、記録のファイル 1 つの内容。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedRecord {
    pub source: MergeSource,
    /// 内容のブロブ ID。ファイルが無いことに決まれば None
    pub blob: Option<String>,
    /// 1 件ずつ合わせて作った内容。どれかの時点のブロブをそのまま使うなら None
    pub composed: Option<Vec<u8>>,
}

/// 内容を決めるのに要るのに、読めない記録。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnreadableSide {
    pub path: String,
    /// `自分の側`・`相手の側`・`分かれる前`
    pub side: &'static str,
    pub reason: String,
}

impl UnreadableSide {
    pub fn text(&self) -> String {
        format!("{} の{}を読めません: {}", self.path, self.side, self.reason)
    }
}

/// 記録ごとの結果。読めなくて決められないものは、その理由。
pub type MergeOutcome = BTreeMap<String, Result<MergedRecord, Vec<UnreadableSide>>>;

/// 3 つの時点の、確認の記録。
#[derive(Debug, Clone, Default)]
pub struct RecordMerge {
    records: BTreeMap<String, Blobs>,
}

/// 両側と分かれる前を比べて、読まずに決まるなら、使う側。
fn one_side<T: PartialEq>(ours: &T, theirs: &T, base: &T) -> Option<MergeSource> {
    if ours == theirs || theirs == base {
        Some(MergeSource::Ours)
    } else if ours == base {
        Some(MergeSource::Theirs)
    } else {
        None
    }
}

impl RecordMerge {
    /// 3 つの時点の、パスとブロブ ID の一覧から作る。確認の記録でないファイルは除く。
    pub fn new(files: Sides<BTreeMap<String, String>>) -> RecordMerge {
        let paths: BTreeSet<&String> = [&files.ours, &files.theirs, &files.base].into_iter().flat_map(BTreeMap::keys).collect();
        let blobs = |path: &String| Sides { ours: files.ours.get(path).cloned(), theirs: files.theirs.get(path).cloned(), base: files.base.get(path).cloned() };
        RecordMerge { records: paths.into_iter().filter(|path| is_record_file(path)).map(|path| (path.clone(), blobs(path))).collect() }
    }

    /// すべての記録の内容を決める。
    pub fn decide(&self, read: &ReadBlob) -> MergeOutcome {
        let mut groups: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
        let mut outcome = MergeOutcome::new();
        for (path, blobs) in &self.records {
            match group_of(path) {
                Some(name) => groups.entry(name).or_default().push(path),
                None => {
                    outcome.insert(path.clone(), decide_items(path, blobs, read));
                }
            }
        }
        for paths in groups.values() {
            outcome.extend(self.decide_group(paths, read));
        }
        let principles = record_file(SignoffKind::Examination, &BundleName::of_stage(Stage::Principles));
        if let Some(blobs) = self.records.get(&principles) {
            outcome.insert(principles.clone(), decide_principles(&principles, blobs, read));
        }
        outcome
    }

    /// 1 つの工程成果物の審査・承認・合議・AI レビュー。両側が変えていれば、合議の記録のほかは相手の側にそろえる。
    fn decide_group(&self, paths: &[&String], read: &ReadBlob) -> MergeOutcome {
        let all = |of: fn(&Blobs) -> &Option<String>| paths.iter().map(|path| of(&self.records[*path])).collect::<Vec<_>>();
        let source = one_side(&all(|b| &b.ours), &all(|b| &b.theirs), &all(|b| &b.base));
        let panel_source = || {
            let panel = paths.iter().find(|path| path.starts_with(&format!("{PANELS_DIR}/")));
            panel.map_or(Ok(MergeSource::Theirs), |path| side_with_more_failures(path, &self.records[*path], read))
        };
        let panel_source = match source.map_or_else(panel_source, Ok) {
            Ok(source) => source,
            Err(unreadable) => return paths.iter().map(|path| ((*path).clone(), Err(unreadable.clone()))).collect(),
        };
        let one = |path: &&String| {
            let own = if path.starts_with(&format!("{PANELS_DIR}/")) { panel_source } else { source.unwrap_or(MergeSource::Theirs) };
            ((*path).clone(), Ok(taken(own, &self.records[*path])))
        };
        paths.iter().map(one).collect()
    }
}

/// 原則の審査の記録。両側が変えていれば相手の側の記録にし、自分の側だけで確定した原則を、未確定の項目として残す。
/// 片側が削除し、もう片側が変えたときは、残っている側の記録を使う。
/// 相手の側の記録にするだけだと、マージで spec/principles.yaml から消えた原則が、審査なしで無くなるため。
/// 片側の記録が無ければ、ある側を残す。
fn decide_principles(path: &str, blobs: &Blobs, read: &ReadBlob) -> Result<MergedRecord, Vec<UnreadableSide>> {
    if let Some(source) = one_side(&blobs.ours, &blobs.theirs, &blobs.base) {
        return Ok(taken(source, blobs));
    }
    if blobs.ours.is_none() || blobs.theirs.is_none() {
        let source = if blobs.theirs.is_none() { MergeSource::Ours } else { MergeSource::Theirs };
        return Ok(taken(source, blobs));
    }
    let sides = three::<Signoff>(path, blobs, read, &|_| Ok(()))?;
    let Some(entries) = merged_entries(&sides.ours.files, &sides.theirs.files, &sides.base.files) else {
        return Ok(taken(MergeSource::Theirs, blobs));
    };
    let files = sorted_by_path(entries);
    let composed = emit(&Signoff { files, ..sides.theirs }.to_yaml()).into_bytes();
    Ok(MergedRecord { source: MergeSource::Both, blob: Some(blob_id(&composed)), composed: Some(composed) })
}

/// まとめて決める記録なら、工程成果物ごとのファイルの名前。
fn group_of(path: &str) -> Option<&str> {
    let (dir, name) = path.rsplit_once('/')?;
    GROUP_DIRS.contains(&dir).then_some(name)
}

/// 片側の内容をそのまま使う。
fn taken(source: MergeSource, blobs: &Blobs) -> MergedRecord {
    let blob = if source == MergeSource::Theirs { &blobs.theirs } else { &blobs.ours };
    MergedRecord { source, blob: blob.clone(), composed: None }
}

/// 続けて通らなかった回数の多い側。同じなら相手の側。マージで回数を減らさないため（INV-0613-STOP-AT-THREE）。
fn side_with_more_failures(path: &str, blobs: &Blobs, read: &ReadBlob) -> Result<MergeSource, Vec<UnreadableSide>> {
    if blobs.ours == blobs.theirs {
        return Ok(MergeSource::Theirs);
    }
    let failures = |blob: &Option<String>, side| {
        let panel = decoded::<Panel>(path, blob, side, read, &|_| Ok(()))?;
        Ok(panel.map_or(0, |panel| panel.failures_in_row()))
    };
    let [ours, theirs] = both(failures(&blobs.ours, "自分の側"), failures(&blobs.theirs, "相手の側"))?;
    Ok(if ours > theirs { MergeSource::Ours } else { MergeSource::Theirs })
}

/// 2 つとも読めれば、その値。読めなければ、読めないものをすべて返す。
fn both<T>(ours: Result<T, UnreadableSide>, theirs: Result<T, UnreadableSide>) -> Result<[T; 2], Vec<UnreadableSide>> {
    match (ours, theirs) {
        (Ok(ours), Ok(theirs)) => Ok([ours, theirs]),
        (ours, theirs) => Err([ours.err(), theirs.err()].into_iter().flatten().collect()),
    }
}

/// ある時点の記録を読み、check で確かめる。その時点に無ければ None。
fn decoded<T: FromNode>(
    path: &str,
    blob: &Option<String>,
    side: &'static str,
    read: &ReadBlob,
    check: &dyn Fn(&T) -> Result<(), String>,
) -> Result<Option<T>, UnreadableSide> {
    let Some(blob) = blob else { return Ok(None) };
    let value = read(blob).and_then(|content| from_str::<T>(&String::from_utf8_lossy(&content)).map_err(|e| e.to_string()));
    let checked = value.and_then(|value| check(&value).map(|()| value));
    checked.map(Some).map_err(|reason| UnreadableSide { path: path.into(), side, reason })
}

/// 案件に 1 つの記録か、対処の記録。両側が変えていれば、1 件ずつ合わせる。
fn decide_items(path: &str, blobs: &Blobs, read: &ReadBlob) -> Result<MergedRecord, Vec<UnreadableSide>> {
    if let Some(source) = one_side(&blobs.ours, &blobs.theirs, &blobs.base) {
        return Ok(taken(source, blobs));
    }
    let content = match path {
        DELEGATIONS_FILE => merged_delegations(&three(path, blobs, read, &|r: &DelegationRecords| {
            let optional = |d| delegation_ends(d).into_iter().filter(|at| !at.is_empty());
            dates(r.delegations.iter().flat_map(|d| [&d.at].into_iter().chain(optional(d))))
        })?),
        ACCEPTANCES_FILE => {
            let check = |r: &WaiverRecords| r.clone().checked().and_then(|r| dates(r.waivers.iter().map(|w| &w.at)));
            merged_waivers(&three(path, blobs, read, &check)?)
        }
        RISKS_FILE => {
            let check = |r: &RiskRecords| r.clone().checked().and_then(|r| dates(r.risks.iter().map(|r| &r.at)));
            merged_risks(&three(path, blobs, read, &check)?)
        }
        RESTARTS_FILE => {
            let check = |r: &RestartRecords| r.clone().checked().and_then(|r| dates(r.restarts.iter().map(|r| &r.at)));
            merged_restarts(&three(path, blobs, read, &check)?)
        }
        _ => merged_resolutions(&three(path, blobs, read, &|r: &ResolutionRecords| dates(r.entries.iter().map(|r| &r.at)))?),
    };
    let composed = content.map(|value| emit(&value).into_bytes());
    Ok(MergedRecord { source: MergeSource::Both, blob: composed.as_deref().map(blob_id), composed })
}

/// 委任の、期限の始まり・承諾・やめた日時。まだなら空。
fn delegation_ends(delegation: &Delegation) -> [&String; 3] {
    [&delegation.confirmed_at, &delegation.completed_at, &delegation.revoked_at]
}

/// 並べ替えに使う日時が、すべて読めるか。
fn dates<'a>(mut all: impl Iterator<Item = &'a String>) -> Result<(), String> {
    all.find(|at| parse_rfc3339(at).is_none()).map_or(Ok(()), |at| Err(format!("日時（{at}）が RFC 3339 の形ではありません")))
}

/// 3 つの時点の記録を読む。無い時点は、空の記録とみなす。
fn three<T: FromNode + Default>(
    path: &str,
    blobs: &Blobs,
    read: &ReadBlob,
    check: &dyn Fn(&T) -> Result<(), String>,
) -> Result<Sides<T>, Vec<UnreadableSide>> {
    let one = |blob, side| decoded::<T>(path, blob, side, read, check).map(Option::unwrap_or_default);
    match (one(&blobs.ours, "自分の側"), one(&blobs.theirs, "相手の側"), one(&blobs.base, "分かれる前")) {
        (Ok(ours), Ok(theirs), Ok(base)) => Ok(Sides { ours, theirs, base }),
        (ours, theirs, base) => Err([ours.err(), theirs.err(), base.err()].into_iter().flatten().collect()),
    }
}

/// 同じ件とみなす値を付けた一覧。1 つの側に同じ件が重なっていれば、何番目かで見分ける。
fn numbered<T, K: PartialEq>(items: &[T], key: impl Fn(&T) -> K) -> Vec<((K, usize), &T)> {
    let mut found: Vec<((K, usize), &T)> = vec![];
    for item in items {
        let key = key(item);
        let count = found.iter().filter(|((k, _), _)| *k == key).count();
        found.push(((key, count), item));
    }
    found
}

/// 1 件ずつ合わせる。相手の側の件、自分の側だけの件の順に返す。
/// 片側だけの追加・変更・削除はそのまま使い、削除と変更が重なれば変更を残す。両側が違う内容にした件は clash で決める。
fn merged_items<T: Clone + PartialEq, K: PartialEq>(sides: Sides<&[T]>, key: impl Fn(&T) -> K, clash: impl Fn(&T, &T) -> T) -> Vec<T> {
    let [ours, theirs, base] = [sides.ours, sides.theirs, sides.base].map(|items| numbered(items, &key));
    let find = |side: &[((K, usize), &T)], key: &(K, usize)| side.iter().find(|(k, _)| k == key).map(|(_, item)| (*item).clone());
    let decide = |key: &(K, usize)| match (find(&ours, key), find(&theirs, key), find(&base, key)) {
        (Some(ours), Some(theirs), base) => {
            Some(match one_side(&Some(&ours), &Some(&theirs), &base.as_ref()) {
                Some(MergeSource::Theirs) => theirs,
                Some(_) => ours,
                None => clash(&ours, &theirs),
            })
        }
        (one, other, base) => one.or(other).filter(|kept| base.as_ref() != Some(kept)),
    };
    let own = ours.iter().filter(|(key, _)| !theirs.iter().any(|(k, _)| k == key));
    theirs.iter().chain(own).filter_map(|(key, _)| decide(key)).collect()
}

/// 日時の古い順に並べる。同じ日時なら、元の順のまま。
fn sort_by_time<T>(items: &mut [T], at: impl Fn(&T) -> &str) {
    items.sort_by_key(|item| parse_rfc3339(at(item)));
}

/// 両側が同じ委任を違う内容にした：期限の始まり・承諾・やめた日時は、それぞれ早いほうを残す。承諾した確認は、残した承諾の側のもの。
fn clashed_delegation(ours: &Delegation, theirs: &Delegation) -> Delegation {
    // 同じ日時なら、先に渡した相手の側が残る
    let earlier = |of: fn(&Delegation) -> &str| earliest([of(theirs), of(ours)]).unwrap_or_default().to_string();
    let completed_at = earlier(|d| &d.completed_at);
    let accepted = if completed_at == theirs.completed_at { theirs } else { ours };
    Delegation {
        confirmed_at: earlier(|d| &d.confirmed_at),
        completed: accepted.completed.clone(),
        completed_at,
        revoked_at: earlier(|d| &d.revoked_at),
        ..theirs.clone()
    }
}

fn merged_delegations(sides: &Sides<DelegationRecords>) -> Option<YamlValue> {
    let items = Sides { ours: &sides.ours.delegations[..], theirs: &sides.theirs.delegations, base: &sides.base.delegations };
    let mut delegations = merged_items(items, |d| (d.story.clone(), d.at.clone()), clashed_delegation);
    sort_by_time(&mut delegations, |d| &d.at);
    (!delegations.is_empty()).then(|| DelegationRecords { delegations, ..DelegationRecords::default() }.to_yaml())
}

fn merged_waivers(sides: &Sides<WaiverRecords>) -> Option<YamlValue> {
    let items = Sides { ours: &sides.ours.waivers[..], theirs: &sides.theirs.waivers, base: &sides.base.waivers };
    let newer = |ours: &Waiver, theirs: &Waiver| if parse_rfc3339(&ours.at) > parse_rfc3339(&theirs.at) { ours.clone() } else { theirs.clone() };
    let mut records = WaiverRecords::default();
    records.replace(merged_items(items, Waiver::key, newer));
    (!records.waivers.is_empty()).then(|| records.to_yaml())
}

fn merged_risks(sides: &Sides<RiskRecords>) -> Option<YamlValue> {
    let items = Sides { ours: &sides.ours.risks[..], theirs: &sides.theirs.risks, base: &sides.base.risks };
    let newer = |ours: &AcceptedRisk, theirs: &AcceptedRisk| if parse_rfc3339(&ours.at) > parse_rfc3339(&theirs.at) { ours.clone() } else { theirs.clone() };
    let mut records = RiskRecords::default();
    records.replace(merged_items(items, AcceptedRisk::key, newer));
    (!records.risks.is_empty()).then(|| records.to_yaml())
}

fn merged_restarts(sides: &Sides<RestartRecords>) -> Option<YamlValue> {
    let items = Sides { ours: &sides.ours.restarts[..], theirs: &sides.theirs.restarts, base: &sides.base.restarts };
    let mut restarts = merged_items(items, Clone::clone, |_, theirs| theirs.clone());
    sort_by_time(&mut restarts, |r| &r.at);
    let mut records = RestartRecords::default();
    restarts.into_iter().for_each(|restart| records.add(restart));
    (!records.restarts.is_empty()).then(|| records.to_yaml())
}

fn merged_resolutions(sides: &Sides<ResolutionRecords>) -> Option<YamlValue> {
    let items = Sides { ours: &sides.ours.entries[..], theirs: &sides.theirs.entries, base: &sides.base.entries };
    let mut entries = merged_items(items, Clone::clone, |_, theirs| theirs.clone());
    sort_by_time(&mut entries, |r| &r.at);
    let head = if sides.theirs.bundle.is_empty() { &sides.ours } else { &sides.theirs };
    (!entries.is_empty()).then(|| ResolutionRecords { entries, ..head.clone() }.to_yaml())
}

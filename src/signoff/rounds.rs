//! 確かめの回数・まとめた確かめ・見直し（04 の「確かめの回数と見直し」）。
//!
//! 工程（検査範囲・戦略設計・戦術設計・機能仕様・実装と検証）ごとに、人が確かめた回数を記録に残す。
//! 前の工程の誤りが見つかったとき、その工程を確かめた回数が目安（既定 2 回）に達していれば、
//! 前の工程の直しを、今の工程の確かめにまとめる（まとめた記録は、前の工程の回数を増やさない）。
//! 回数が目安を超えるときや、1 回の確かめが重すぎるときは、工程を一から見直すこと（sdh restart）を人に提案する。
//! 提案するだけで、見直すかどうか、どの工程から見直すかは人が決める。見直すと、その工程から後の回数は 0 に戻る。
//! 実装と検証（verify）を確かめると、作業は終わる。その後に始めた作業（機能の追加など）では、すべての工程の回数を 0 から数える。
//! 変更要求（change）は、本番で動き始めた後の変更なので、ここでは数えない。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{KIND_APPROVAL, KIND_EXAMINATION, Record, VALID, all_bundles, diff, evaluate, feature_files, files, load, parse};
use crate::gitx;
use crate::spec::{ContextMap, Flow, Model, Spec};
use crate::util::join;
use crate::yaml::Out;

pub const RESTARTS_PATH: &str = "spec/restarts.yaml";
pub const RESTARTS_FORMAT: &str = "sdh/restarts@1";

/// 回数を数える工程の順。変更要求（change）は入らない。
pub const ORDER: &[&str] = &["field", "strategy", "model", "feature", "verify"];

/// 1 つの工程を確かめる回数の目安の既定値。超えると、見直しを提案する。
pub const DEFAULT_ROUNDS: i64 = 2;
/// 1 回の確かめに入る工程の数の目安の既定値（自分の工程を含む）。この数以上で提案する。
pub const DEFAULT_MAX_STAGES: i64 = 3;
/// 差分の行の割合（百分率）の目安の既定値。
pub const DEFAULT_DIFF_PERCENT: i64 = 20;
/// 主要な要素（コンテキスト・集約・流れ）の追加・削除の割合（百分率）の目安の既定値。
pub const DEFAULT_ROOT_PERCENT: i64 = 10;
/// 影響を受ける機能仕様の割合（百分率）の目安の既定値。
pub const DEFAULT_FEATURE_PERCENT: i64 = 50;

/// 見直しの記録 1 件。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Restart {
    /// 見直し始める工程（field・strategy・model・feature・verify）
    pub from: String,
    pub reason: String,
    pub by: String,
    pub at: String,
}

/// 見直しの記録（spec/restarts.yaml）。sdh restart だけが書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Restarts {
    pub format: String,
    pub restarts: Vec<Restart>,
}

crate::yaml_struct!(Restart { from: String = "from", reason: String = "reason", by: String = "by", at: String = "at" });
crate::yaml_struct!(Restarts { format: String = "format", restarts: Vec<Restart> = "restarts" });

impl Restarts {
    pub fn to_yaml(&self) -> Out {
        let one = |r: &Restart| {
            Out::Map(vec![
                ("from".into(), Out::Str(r.from.clone())),
                ("reason".into(), Out::Str(r.reason.clone())),
                ("by".into(), Out::Str(r.by.clone())),
                ("at".into(), Out::Str(r.at.clone())),
            ])
        };
        Out::Map(vec![("format".into(), Out::Str(self.format.clone())), ("restarts".into(), Out::Seq(self.restarts.iter().map(one).collect()))])
    }
}

/// 見直しの記録を読む。無ければ空の記録。
pub fn load_restarts(root: &Path) -> Result<Restarts, String> {
    let b = match std::fs::read(join(root, RESTARTS_PATH)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Restarts { format: RESTARTS_FORMAT.into(), ..Default::default() }),
        Err(e) => return Err(e.to_string()),
    };
    let r: Restarts = crate::yaml::from_str(&String::from_utf8_lossy(&b)).map_err(|e| format!("{RESTARTS_PATH} を読めません: {e}"))?;
    if r.format != RESTARTS_FORMAT {
        return Err(format!("{RESTARTS_PATH} の format が {RESTARTS_FORMAT} ではありません"));
    }
    Ok(r)
}

/// 見直しの記録を書き、置き場所を返す。
pub fn save_restarts(root: &Path, r: &Restarts) -> Result<String, String> {
    let abs = join(root, RESTARTS_PATH);
    if let Some(d) = abs.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&abs, crate::yaml::emit(&r.to_yaml())).map_err(|e| e.to_string())?;
    Ok(RESTARTS_PATH.into())
}

/// 工程の順の位置。数えない工程成果物（change）は None。
pub fn order_index(bundle: &str) -> Option<usize> {
    let name = bundle.split(':').next().unwrap_or(bundle);
    ORDER.iter().position(|x| *x == name)
}

/// その工程に及ぶ見直しの回数（その工程か、それより前の工程から見直した回数）。
pub fn epoch(r: &Restarts, bundle: &str) -> i64 {
    let Some(i) = order_index(bundle) else { return 0 };
    r.restarts.iter().filter(|x| order_index(&x.from).is_some_and(|j| j <= i)).count() as i64
}

/// 見直しを提案する目安（harness.yaml の review.rework。書かれていなければ既定の値）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub rounds: i64,
    pub max_stages: i64,
    pub diff_percent: i64,
    pub root_percent: i64,
    pub feature_percent: i64,
}

pub fn limits(s: &Spec) -> Limits {
    let rw = s.harness.as_ref().and_then(|h| h.value.review.as_ref()).and_then(|r| r.rework.as_ref());
    let get = |f: fn(&crate::spec::Rework) -> Option<i64>, d: i64| rw.and_then(f).unwrap_or(d);
    Limits {
        rounds: get(|r| r.rounds, DEFAULT_ROUNDS),
        max_stages: get(|r| r.max_stages, DEFAULT_MAX_STAGES),
        diff_percent: get(|r| r.diff_percent, DEFAULT_DIFF_PERCENT),
        root_percent: get(|r| r.root_percent, DEFAULT_ROOT_PERCENT),
        feature_percent: get(|r| r.feature_percent, DEFAULT_FEATURE_PERCENT),
    }
}

/// 記録の日時（at）。読めなければ None。時間帯の違う記録も比べられるよう、日時として読む。
fn record_time(r: &Record) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    chrono::DateTime::parse_from_rfc3339(&r.at).ok()
}

/// 工程成果物の、いちばん新しい確かめの記録（審査・承認のどちらか。見直しの回数・日時・回数が大きいほう）。
/// 作業が終わった後は回数が 1 に戻るので、回数より日時を先に比べる。
pub fn latest_record(root: &Path, bundle: &str) -> Option<Record> {
    [KIND_EXAMINATION, KIND_APPROVAL].iter().filter_map(|k| load(root, k, bundle).ok().flatten()).max_by_key(|r| (r.epoch, record_time(r), r.round))
}

/// 前の作業が終わった日時：実装と検証（verify）の、いちばん新しい確かめの記録の日時。
/// verify を確かめられるのは、前の工程がすべて有効なときだけなので、この日時で作業がひと区切りついている。
pub fn completed_at(root: &Path) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    [KIND_EXAMINATION, KIND_APPROVAL].iter().filter_map(|k| load(root, k, "verify").ok().flatten()).filter_map(|r| record_time(&r)).max()
}

/// 前の見直しと、前の作業の終わり（verify の確かめ）の後に、その工程を確かめた回数（まとめて確かめた記録は数えない）。
/// 作業が終わった後に始めた作業（機能の追加など）は、新しい作業なので、すべての工程を 0 回から数える。
pub fn rounds_used(s: &Spec, bundle: &str) -> i64 {
    if order_index(bundle).is_none() {
        return 0;
    }
    let ep = epoch(&load_restarts(&s.root).unwrap_or_default(), bundle);
    let done = completed_at(&s.root);
    match latest_record(&s.root, bundle) {
        None => 0,
        Some(rec) if rec.epoch != ep => 0,
        // 前の作業の中の記録（verify の確かめと一緒にまとめて書いた記録と、verify 自身の記録を含む）
        Some(rec) if done.is_some_and(|d| record_time(&rec).is_none_or(|t| t <= d)) => 0,
        // 回数を数える前の版の記録は、1 回として数える
        Some(rec) => rec.round.max(1),
    }
}

/// 今の工程（bundle）の確かめに、まとめて確かめる前の工程を、工程の順で返す。
/// 前の工程がすべて有効なら空。有効でない前の工程のうち、いちばん前のものを確かめた回数が目安に達していなければ、
/// まとめられないので、その工程の名前を Err で返す（先にその工程を確かめる）。
pub fn plan_fold(s: &Spec, bundle: &str, tool_version: &str) -> Result<Vec<String>, String> {
    let Some(i) = order_index(bundle) else { return Ok(vec![]) };
    let existing = all_bundles(s);
    let invalid: Vec<String> = ORDER[..i]
        .iter()
        .filter(|b| existing.iter().any(|e| e == *b))
        .filter(|b| evaluate(s, b, tool_version).status != VALID)
        .map(|b| b.to_string())
        .collect();
    let Some(first) = invalid.first() else { return Ok(vec![]) };
    let l = limits(s);
    if l.rounds == 0 || rounds_used(s, first) < l.rounds {
        return Err(first.clone());
    }
    Ok(invalid)
}

/// 見直し始める工程の候補（直しの起点）：工程の順で、いちばん前の有効でない工程。すべて有効なら None。
pub fn origin(s: &Spec, tool_version: &str) -> Option<String> {
    let existing = all_bundles(s);
    ORDER.iter().filter(|b| existing.iter().any(|e| e == *b)).find(|b| evaluate(s, b, tool_version).status != VALID).map(|b| b.to_string())
}

/// 1 回の確かめの重さ。前回の確かめの記録からの変わり方を数える。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Weight {
    /// この確かめに入る工程成果物（工程の順。自分の工程を含む）
    pub stages: Vec<String>,
    /// 前回の確かめの記録があるか（無ければ、差分の目安は数えない）
    pub has_base: bool,
    /// 足した行と消した行の数
    pub changed_lines: usize,
    /// 今の行の数と消した行の数の和（すべて書き換えれば、changed_lines と同じになる）
    pub total_lines: usize,
    /// 足したか消した主要な要素（コンテキスト・集約・流れ）
    pub root_changed: Vec<String>,
    /// 前回と今の主要な要素を合わせた数
    pub root_total: usize,
    /// 変わったファイルに触れる機能仕様
    pub features_hit: Vec<String>,
    pub features_total: usize,
}

/// 主要な要素の名前の集まりを、ファイルの中身から作る。
fn root_elements(path: &str, text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if path == "spec/strategic/context-map.yaml" {
        if let Ok(m) = crate::yaml::from_str::<ContextMap>(text) {
            out.extend(m.contexts.iter().map(|c| format!("コンテキスト {}", c.name)));
        }
    } else if path.starts_with("spec/contexts/") && path.ends_with("/model.yaml") {
        if let Ok(m) = crate::yaml::from_str::<Model>(text) {
            out.extend(m.aggregates.iter().map(|a| format!("集約 {}/{}", m.context, a.name)));
        }
    } else if path.starts_with("spec/flows/")
        && let Ok(f) = crate::yaml::from_str::<Flow>(text)
        && !f.id.is_empty()
    {
        out.insert(format!("流れ {}", f.id));
    }
    out
}

fn lines(t: &str) -> usize {
    let t = t.trim_end_matches('\n');
    if t.is_empty() { 0 } else { t.split('\n').count() }
}

/// 今の工程（bundle）の確かめと、まとめる前の工程（fold）の重さを求める。
pub fn weight(s: &Spec, bundle: &str, fold: &[String]) -> Weight {
    let mut set: BTreeSet<String> = fold.iter().cloned().collect();
    set.insert(bundle.to_string());
    let mut stages: Vec<String> = set.into_iter().collect();
    stages.sort_by_key(|b| order_index(b).unwrap_or(usize::MAX));
    let mut w = Weight { stages: stages.clone(), ..Default::default() };

    // 前回の確かめの中身：ファイルごとに、そのファイルを持ついちばん前の工程の記録のブロブ ID を使う。
    // 数えるのは、前に確かめたことのある工程のファイルだけ（初めて確かめる工程の中身は、戻りではなく新しく書いたもの）
    let mut base: BTreeMap<String, String> = BTreeMap::new();
    let mut scope: BTreeSet<String> = BTreeSet::new();
    for b in &stages {
        if let Some(rec) = latest_record(&s.root, b) {
            w.has_base = true;
            for f in rec.files.iter().filter(|f| !f.path.contains('#')) {
                base.entry(f.path.clone()).or_insert_with(|| f.blob.clone());
            }
            scope.extend(files(s, b).unwrap_or_default());
        }
    }
    if !w.has_base {
        return w;
    }
    let mut changed: BTreeSet<String> = BTreeSet::new();
    let (mut old_root, mut new_root) = (BTreeSet::new(), BTreeSet::new());
    for f in &scope {
        let cur = String::from_utf8_lossy(&std::fs::read(join(&s.root, f)).unwrap_or_default()).into_owned();
        new_root.extend(root_elements(f, &cur));
        let old = base.get(f).and_then(|blob| {
            if super::blob_id(cur.as_bytes()) == *blob {
                return Some(cur.clone());
            }
            gitx::show(&s.root, blob)
        });
        if let Some(o) = &old {
            old_root.extend(root_elements(f, o));
        }
        match old {
            Some(o) if o == cur => w.total_lines += lines(&cur),
            Some(o) => {
                let (_, add, del) = diff(o.trim_end_matches('\n'), cur.trim_end_matches('\n'));
                w.changed_lines += add + del;
                w.total_lines += lines(&cur) + del;
                changed.insert(f.clone());
            }
            // 前回の確かめに無いファイル（中身を取り出せないものも、すべて変わったとみなす）
            None => {
                w.changed_lines += lines(&cur);
                w.total_lines += lines(&cur);
                changed.insert(f.clone());
            }
        }
    }
    // 前回の確かめにあって、今は無いファイル
    for (f, blob) in &base {
        if scope.contains(f) {
            continue;
        }
        let o = gitx::show(&s.root, blob).unwrap_or_default();
        old_root.extend(root_elements(f, &o));
        w.changed_lines += lines(&o);
        w.total_lines += lines(&o);
        changed.insert(f.clone());
    }
    w.root_changed = old_root.symmetric_difference(&new_root).cloned().collect();
    w.root_total = old_root.union(&new_root).count();
    w.features_total = s.features.len();
    for f in &s.features {
        if feature_files(s, &f.value.id).iter().any(|p| changed.contains(p)) {
            w.features_hit.push(f.value.id.clone());
        }
    }
    w
}

fn percent(n: usize, d: usize) -> i64 {
    if d == 0 { 0 } else { ((n * 100 + d / 2) / d) as i64 }
}

/// 割合が目安に達しているか（目安が 0 なら使わない）。
fn reached(n: usize, d: usize, limit: i64) -> bool {
    limit > 0 && d > 0 && (n as i64) * 100 >= limit * d as i64
}

/// 見直しの提案。目安ごとの様子（lines）と、目安を超えたもの（over）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Proposal {
    pub lines: Vec<String>,
    pub over: Vec<String>,
}

/// 重さと回数から、見直しを提案するかを決める。決めるのは提案だけで、見直すかどうかは人が決める。
pub fn propose(s: &Spec, bundle: &str, fold: &[String]) -> Proposal {
    let mut p = Proposal::default();
    if order_index(bundle).is_none() {
        return p;
    }
    let l = limits(s);
    let next = rounds_used(s, bundle) + 1;
    let mark = |over: bool| if over { "目安を超えた" } else { "目安の内" };
    let add = |p: &mut Proposal, over: bool, text: String| {
        p.lines.push(format!("[{}] {text}", mark(over)));
        if over {
            p.over.push(text);
        }
    };
    if l.rounds > 0 {
        add(&mut p, next > l.rounds, format!("{bundle} を確認するのは、見直しの後 {next} 回目（目安 {} 回まで）", l.rounds));
    }
    let w = weight(s, bundle, fold);
    if l.max_stages > 0 {
        add(
            &mut p,
            w.stages.len() as i64 >= l.max_stages,
            format!("1 回の確認に入る工程：{} 工程（{}。目安 {} 工程以上で提案）", w.stages.len(), w.stages.join("・"), l.max_stages),
        );
    }
    if !w.has_base {
        return p;
    }
    if l.diff_percent > 0 && w.total_lines > 0 {
        add(
            &mut p,
            reached(w.changed_lines, w.total_lines, l.diff_percent),
            format!("前回の確認からの差分：{}%（{} 行 / {} 行。目安 {}%）", percent(w.changed_lines, w.total_lines), w.changed_lines, w.total_lines, l.diff_percent),
        );
    }
    if l.root_percent > 0 && w.root_total > 0 {
        let list = if w.root_changed.is_empty() { String::new() } else { format!("：{}", w.root_changed.join("・")) };
        add(
            &mut p,
            reached(w.root_changed.len(), w.root_total, l.root_percent),
            format!(
                "主要な要素（コンテキスト・集約・流れ）の追加・削除：{}%（{} / {}。目安 {}%）{list}",
                percent(w.root_changed.len(), w.root_total),
                w.root_changed.len(),
                w.root_total,
                l.root_percent
            ),
        );
    }
    if l.feature_percent > 0 && w.features_total > 0 {
        add(
            &mut p,
            reached(w.features_hit.len(), w.features_total, l.feature_percent),
            format!(
                "変わったファイルに触れる機能仕様：{}%（{} / {}。目安 {}%）",
                percent(w.features_hit.len(), w.features_total),
                w.features_hit.len(),
                w.features_total,
                l.feature_percent
            ),
        );
    }
    p
}

/// まとめて確かめるときに、前の工程に書く記録（前の工程の回数のまま、via に今の工程を書く）。
pub fn folded_record(s: &Spec, prev: &str, via: &str, kind: &str, by: &str, at: &str, tool_version: &str, files: Vec<super::FileBlob>) -> Record {
    let ep = epoch(&load_restarts(&s.root).unwrap_or_default(), prev);
    Record {
        format: super::FORMAT.into(),
        kind: kind.into(),
        bundle: prev.into(),
        by: by.into(),
        at: at.into(),
        tool_version: tool_version.into(),
        files,
        round: rounds_used(s, prev).max(1),
        epoch: ep,
        via: via.into(),
    }
}

/// 自分の工程で確かめるときの回数と、見直しの回数。
pub fn next_round(s: &Spec, bundle: &str) -> (i64, i64) {
    if order_index(bundle).is_none() {
        return (0, 0);
    }
    (rounds_used(s, bundle) + 1, epoch(&load_restarts(&s.root).unwrap_or_default(), bundle))
}

/// 見直し始める工程として指定できるか。
pub fn restart_stage(name: &str) -> Result<(), String> {
    if parse(name).is_ok() && order_index(name).is_some() {
        return Ok(());
    }
    Err(format!("見直し始める工程は {} のどれかです", ORDER.join("・")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epochs() {
        let r = Restarts {
            format: RESTARTS_FORMAT.into(),
            restarts: vec![Restart { from: "strategy".into(), ..Default::default() }, Restart { from: "feature".into(), ..Default::default() }],
        };
        assert_eq!(epoch(&r, "field"), 0);
        assert_eq!(epoch(&r, "strategy"), 1);
        assert_eq!(epoch(&r, "model"), 1);
        assert_eq!(epoch(&r, "verify"), 2);
        assert_eq!(epoch(&r, "change:CHG-0001"), 0);
    }

    #[test]
    fn restarts_round_trip() {
        let src = "format: sdh/restarts@1\nrestarts:\n    - from: field\n      reason: 検査範囲が足りない\n      by: a@example.com\n      at: \"2026-12-15T10:00:00+09:00\"\n";
        let r: Restarts = crate::yaml::from_str(src).unwrap();
        assert_eq!(r.restarts.len(), 1);
        assert_eq!(crate::yaml::emit(&r.to_yaml()), src);
    }

    #[test]
    fn ratios() {
        assert!(reached(20, 100, 20));
        assert!(!reached(19, 100, 20));
        assert!(!reached(100, 100, 0), "目安 0 は使わない");
        assert_eq!(percent(1, 3), 33);
        assert_eq!(percent(0, 0), 0);
        assert!(restart_stage("model").is_ok());
        assert!(restart_stage("change").is_err());
    }

    #[test]
    fn root_elements_from_text() {
        let m = "format: sdh/model@1\ncontext: ordering\naggregates:\n  - name: Order\n  - name: Cart\n";
        let got: Vec<String> = root_elements("spec/contexts/ordering/model.yaml", m).into_iter().collect();
        assert_eq!(got, vec!["集約 ordering/Cart", "集約 ordering/Order"]);
        let c = "format: sdh/context-map@1\ncontexts:\n  - name: ordering\n";
        assert_eq!(root_elements("spec/strategic/context-map.yaml", c).len(), 1);
    }
}

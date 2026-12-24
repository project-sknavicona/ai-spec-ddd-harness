//! 前回の確認からの変更の量：変わった行・主要な要素・触れる機能仕様を数える。見直しを提案するかを決めるのに使う。

use std::collections::{BTreeMap, BTreeSet};

use super::line_diff::LineDiff;
use super::signoff::Signoff;
use crate::foundation::domain::digest::blob_id;
use crate::foundation::domain::yaml_decode::from_str;
use crate::specification::domain::bundle::feature_files;
use crate::specification::domain::context_map::ContextMap;
use crate::specification::domain::flow::Flow;
use crate::specification::domain::model::Model;
use crate::specification::domain::spec::Spec;

/// 数えた数と、もとになる全体の数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Share {
    pub count: usize,
    pub total: usize,
}

impl Share {
    /// 四捨五入した百分率。表示に使う。
    pub fn percent(self) -> usize {
        if self.total == 0 { 0 } else { (self.count * 100 + self.total / 2) / self.total }
    }

    /// 割合が limit（百分率）以上か。四捨五入しない値で比較する。
    pub fn reaches(self, limit: i64) -> bool {
        (self.count as i64) * 100 >= limit * self.total as i64
    }
}

/// 変更の量。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeAmount {
    /// 足した行と消した行の、今の行と消した行の合計に対する割合
    pub lines: Share,
    /// 足すか消した、主要な要素（コンテキスト・集約・流れ）。文字の順
    pub changed_elements: Vec<String>,
    /// 主要な要素の、前回と今を合わせたものに対する割合
    pub elements: Share,
    /// 変わったファイルに触れる機能仕様の割合
    pub features: Share,
}

/// 前に確認したことのある工程成果物の、いちばん新しい記録と、今のファイル。
pub struct ConfirmedBundle {
    pub record: Signoff,
    pub files: Vec<String>,
}

/// 中身を読む手段。
pub struct Contents<'a> {
    /// 今のファイルの中身
    pub current: &'a dyn Fn(&str) -> String,
    /// ブロブ ID の中身。取り出せなければ None
    pub recorded: &'a dyn Fn(&str) -> Option<String>,
}

/// 足しながら数える途中の値。
#[derive(Default)]
struct Counter {
    lines: Share,
    old_elements: BTreeSet<String>,
    new_elements: BTreeSet<String>,
    changed_files: BTreeSet<String>,
}

impl ChangeAmount {
    /// 変更の量を数える。bundles は、1 回の確認に入る工程成果物のうち、前回の記録があるもの（工程の順）。
    /// 初めて確認する工程の内容は、新しく書いたものなので数えない。
    pub fn measure(spec: &Spec, bundles: &[ConfirmedBundle], contents: &Contents) -> ChangeAmount {
        // 同じファイルが複数の記録にあれば、前の工程の記録を使う
        let mut recorded: BTreeMap<&str, &str> = BTreeMap::new();
        for file in bundles.iter().flat_map(|b| &b.record.files).filter(|f| !f.is_derived()) {
            recorded.entry(&file.path).or_insert(&file.blob);
        }
        let current: BTreeSet<&str> = bundles.iter().flat_map(|b| &b.files).map(String::as_str).collect();
        let mut counter = Counter::default();
        for path in &current {
            let new = (contents.current)(path);
            let old = recorded.get(path).and_then(|blob| if blob_id(new.as_bytes()) == **blob { Some(new.clone()) } else { (contents.recorded)(blob) });
            counter.compare(path, old.as_deref(), &new);
        }
        for (path, blob) in recorded.iter().filter(|(path, _)| !current.contains(*path)) {
            counter.removed(path, &(contents.recorded)(blob).unwrap_or_default());
        }
        counter.finish(spec)
    }
}

impl Counter {
    /// 今あるファイルを数える。old が None（前回の記録に無いか、取り出せない）なら、すべての行が変わったとみなす。
    fn compare(&mut self, path: &str, old: Option<&str>, new: &str) {
        self.new_elements.extend(main_elements(path, new));
        self.lines.total += line_count(new);
        match old {
            Some(old) => {
                self.old_elements.extend(main_elements(path, old));
                if old == new {
                    return;
                }
                let diff = LineDiff::between(old.trim_end_matches('\n'), new.trim_end_matches('\n'));
                self.lines.count += diff.added + diff.removed;
                self.lines.total += diff.removed;
            }
            None => self.lines.count += line_count(new),
        }
        self.changed_files.insert(path.to_string());
    }

    /// 前回の記録にあり、今は無いファイルを数える。
    fn removed(&mut self, path: &str, old: &str) {
        self.old_elements.extend(main_elements(path, old));
        self.lines.count += line_count(old);
        self.lines.total += line_count(old);
        self.changed_files.insert(path.to_string());
    }

    fn finish(self, spec: &Spec) -> ChangeAmount {
        let changed_elements: Vec<String> = self.old_elements.symmetric_difference(&self.new_elements).cloned().collect();
        let touches_changed = |id: &str| feature_files(spec, id).iter().any(|path| self.changed_files.contains(path));
        ChangeAmount {
            lines: self.lines,
            elements: Share { count: changed_elements.len(), total: self.old_elements.union(&self.new_elements).count() },
            changed_elements,
            features: Share { count: spec.features.iter().filter(|f| touches_changed(&f.value.id)).count(), total: spec.features.len() },
        }
    }
}

/// ファイルに書いてある、主要な要素の名前。読めないファイルと、ほかの種類のファイルでは空。
fn main_elements(path: &str, text: &str) -> Vec<String> {
    if path == "spec/strategic/context-map.yaml" {
        let map: ContextMap = from_str(text).unwrap_or_default();
        map.contexts.iter().map(|c| format!("コンテキスト {}", c.name)).collect()
    } else if path.starts_with("spec/contexts/") && path.ends_with("/model.yaml") {
        let model: Model = from_str(text).unwrap_or_default();
        model.aggregates.iter().map(|a| format!("集約 {}/{}", model.context, a.name)).collect()
    } else if path.starts_with("spec/flows/") {
        let flow: Flow = from_str(text).unwrap_or_default();
        if flow.id.is_empty() { vec![] } else { vec![format!("流れ {}", flow.id)] }
    } else {
        vec![]
    }
}

/// 行の数。最後の改行の後は数えない。
fn line_count(text: &str) -> usize {
    match text.trim_end_matches('\n') {
        "" => 0,
        text => text.split('\n').count(),
    }
}

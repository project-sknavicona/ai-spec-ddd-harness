//! 工程成果物：工程の終わりにまとめて確認するもの。工程の順と、入るファイルを決める。
//! 審査と承認のどちらで確認するかと、確認の記録は、確認（confirmation）が持つ。

use std::collections::BTreeSet;
use std::fmt;

use super::principle::PRINCIPLES_FILE;
use super::project_files::ProjectFiles;
use super::spec::Spec;
use crate::foundation::domain::path::base;
use crate::foundation::domain::text::quote;

/// 工程。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// 検査範囲
    Field,
    /// 戦略設計
    Strategy,
    /// 戦術設計
    Model,
    /// 機能仕様
    Feature,
    /// 実装と検証
    Verify,
    /// 変更要求。ほかの工程と違い、前の工程を持たない
    Change,
    /// 原則。工程の順の外にあり、前の工程を持たず、どの工程の前の工程にもならない。[`Stage::ALL`] には入れない
    Principles,
}

impl Stage {
    /// すべての工程（順のとおり）。
    pub const ALL: [Stage; 6] = [Stage::Field, Stage::Strategy, Stage::Model, Stage::Feature, Stage::Verify, Stage::Change];

    /// 工程の名前（`field` など）。
    pub fn name(self) -> &'static str {
        match self {
            Stage::Field => "field",
            Stage::Strategy => "strategy",
            Stage::Model => "model",
            Stage::Feature => "feature",
            Stage::Verify => "verify",
            Stage::Change => "change",
            Stage::Principles => "principles",
        }
    }

    pub fn from_name(name: &str) -> Option<Stage> {
        Stage::ALL.into_iter().chain([Stage::Principles]).find(|stage| stage.name() == name)
    }

    /// 前の工程（INV-0207-ORDER）。field と change には無い。
    pub fn previous(self) -> Option<Stage> {
        match self {
            Stage::Field | Stage::Change | Stage::Principles => None,
            Stage::Strategy => Some(Stage::Field),
            Stage::Model => Some(Stage::Strategy),
            Stage::Feature => Some(Stage::Model),
            Stage::Verify => Some(Stage::Feature),
        }
    }
}

/// 工程成果物の名前（`model`、`change:CHG-0003` など）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BundleName {
    stage: Stage,
    /// 変更要求の ID。ほかの工程では空
    change: String,
}

impl BundleName {
    /// 変更要求でない工程の名前。
    pub fn of_stage(stage: Stage) -> BundleName {
        BundleName { stage, change: String::new() }
    }

    /// 変更要求の名前。
    pub fn of_change(id: &str) -> BundleName {
        BundleName { stage: Stage::Change, change: id.to_string() }
    }

    /// 文字列から読む。ID は change にだけ付ける（INV-0208-NAME）。
    pub fn parse(written: &str) -> Result<BundleName, String> {
        let (name, id) = written.split_once(':').unwrap_or((written, ""));
        let Some(stage) = Stage::from_name(name) else {
            return Err(format!("工程成果物 {} はありません（field・strategy・model・feature・verify・change:<ID>）", quote(written)));
        };
        match (stage, id.is_empty()) {
            (Stage::Change, true) => Err("工程成果物 change には ID が要ります（例：change:CHG-0003）".into()),
            (Stage::Change, false) => Ok(BundleName::of_change(id)),
            (_, true) => Ok(BundleName::of_stage(stage)),
            (Stage::Feature | Stage::Verify, false) => Err(format!("工程成果物 {name} は、機能全部をまとめて確認します。ID は付けません（{name}）")),
            (_, false) => Err(format!("工程成果物 {name} に ID は付けません")),
        }
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// 変更要求の ID。変更要求でなければ空。
    pub fn change(&self) -> &str {
        &self.change
    }

    /// 前の工程の工程成果物の名前。
    pub fn previous(&self) -> Option<BundleName> {
        self.stage.previous().map(BundleName::of_stage)
    }

    /// 記録のファイルの保存先。ファイル名に `:` を使えない OS があるので、`-` に置き換える。
    /// dir は [`record_place`](super::record_place) の `APPROVALS_DIR` など。
    pub fn record_file(&self, dir: &str) -> String {
        format!("{dir}/{}.yaml", self.to_string().replace(':', "-"))
    }
}

impl fmt::Display for BundleName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.stage {
            Stage::Change => write!(f, "change:{}", self.change),
            stage => f.write_str(stage.name()),
        }
    }
}

/// 記録のファイル名から、書いた工程成果物の名前を求める（`change-CHG-0003.yaml` → `change:CHG-0003`）。
/// 機能ごとに確認していた前の版の記録（`feature-FEAT-0012.yaml`）は `feature:FEAT-0012` になり、今の名前としては読めない。
pub fn name_in_record_file(path: &str) -> String {
    let file = base(path);
    let stem = file.strip_suffix(".yaml").unwrap_or(file);
    match stem.split_once('-') {
        Some((name, id)) if Stage::from_name(name).is_some() => format!("{name}:{id}"),
        _ => stem.to_string(),
    }
}

/// 前の版の、機能ごとの名前（`feature:FEAT-0012`・`verify:FEAT-0012`）を、今の名前に直す。前の版で書いた受容の記録を読むため。
pub fn current_name(written: &str) -> &str {
    match written.split_once(':') {
        Some((name @ ("feature" | "verify"), _)) => name,
        _ => written,
    }
}

/// 集約 Bundle：工程成果物の名前と、入るファイル。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bundle {
    pub name: BundleName,
    /// 入るファイル。あるものだけを、パスの順に並べる
    pub files: Vec<String>,
}

impl Bundle {
    /// 入るファイルを求める。工程の名前と仕様の内容だけで決まる（INV-0206-FILES）。
    pub fn collect(spec: &Spec, name: &BundleName, files: &dyn ProjectFiles) -> Result<Bundle, String> {
        let paths = match name.stage {
            Stage::Field => field_files(),
            Stage::Strategy => strategy_files(files),
            Stage::Model => [model_files(files), field_files(), strategy_files(files)].concat(),
            Stage::Feature | Stage::Verify => spec.features.iter().flat_map(|f| feature_files(spec, &f.value.id)).collect(),
            Stage::Change => change_files(spec, &name.change)?,
            Stage::Principles => vec![PRINCIPLES_FILE.into()],
        };
        let existing: BTreeSet<String> = paths.into_iter().filter(|path| !path.is_empty() && files.exists(path)).collect();
        Ok(Bundle { name: name.clone(), files: existing.into_iter().collect() })
    }
}

fn field_files() -> Vec<String> {
    vec!["spec/field.yaml".into()]
}

fn strategy_files(files: &dyn ProjectFiles) -> Vec<String> {
    [files.matching("spec/strategic/*.yaml"), files.matching("spec/flows/*.yaml")].concat()
}

fn model_files(files: &dyn ProjectFiles) -> Vec<String> {
    [files.matching("spec/contexts/*/model.yaml"), vec!["spec/laws.yaml".into(), "spec/polestars.yaml".into()]].concat()
}

fn change_files(spec: &Spec, id: &str) -> Result<Vec<String>, String> {
    let change = spec.changes.iter().rfind(|c| c.value.id == id).ok_or_else(|| format!("変更要求 {id} がありません"))?;
    let mut paths = vec![change.path.clone()];
    for element in &change.value.affects {
        // 公開契約とほかの要素が同じ名前なら、両方のファイルを入れる
        let contract = spec.positions.of_contract(element).map(|at| at.file.as_str());
        paths.extend([spec.file_of(element), contract].into_iter().flatten().map(str::to_string));
    }
    Ok(paths)
}

/// 機能仕様 1 つと、それが `touches` で参照する要素のファイル（モデル・流れなど）。パスの順。
/// 仕様から求めるだけなので、無いファイルのパスも返す。
pub fn feature_files(spec: &Spec, id: &str) -> Vec<String> {
    let Some(feature) = spec.features.iter().rfind(|f| f.value.id == id) else { return vec![] };
    let mut paths = BTreeSet::from([feature.path.clone()]);
    for touches in feature.value.requirements.iter().filter_map(|r| r.touches.as_ref()) {
        if !touches.context.is_empty() {
            paths.insert(format!("spec/contexts/{}/model.yaml", touches.context));
        }
        let elements = touches.flows.iter().chain(&touches.elements);
        paths.extend(elements.filter_map(|element| spec.file_of(element)).map(str::to_string));
    }
    paths.into_iter().collect()
}

/// 仕様のファイルが、どの工程で書くものか。工程成果物の中身でない仕様（観測記録・変更要求・記録など）は None。
pub fn stage_of_file(path: &str) -> Option<Stage> {
    let below = |dirs: &[&str]| dirs.iter().any(|dir| path.starts_with(dir));
    match path {
        "spec/field.yaml" => Some(Stage::Field),
        "spec/laws.yaml" | "spec/polestars.yaml" => Some(Stage::Model),
        _ if below(&["spec/strategic/", "spec/flows/"]) => Some(Stage::Strategy),
        _ if below(&["spec/contexts/"]) => Some(Stage::Model),
        _ if below(&["spec/features/"]) => Some(Stage::Feature),
        _ => None,
    }
}

/// 仕様にある工程成果物の名前をすべて返す（工程の順。変更要求はファイルの順）。機能仕様が無ければ、feature と verify は無い。
pub fn bundle_names(spec: &Spec) -> Vec<BundleName> {
    let stages = Stage::ALL.into_iter().filter(|stage| match stage {
        Stage::Feature | Stage::Verify => !spec.features.is_empty(),
        Stage::Change => false,
        _ => true,
    });
    stages.map(BundleName::of_stage).chain(spec.changes.iter().map(|c| BundleName::of_change(&c.value.id))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_file_names() {
        let name = BundleName::parse("change:CHG-0003").unwrap();
        let path = name.record_file("spec/approvals");
        assert_eq!(path, "spec/approvals/change-CHG-0003.yaml");
        assert_eq!(name_in_record_file(&path), "change:CHG-0003");
        assert_eq!(name_in_record_file("spec/approvals/model.yaml"), "model");
        assert_eq!(current_name("feature:FEAT-0012"), "feature");
        assert_eq!(current_name("change:CHG-0003"), "change:CHG-0003");
    }

    #[test]
    fn stages_follow_one_order() {
        let previous: Vec<Option<&str>> = Stage::ALL.iter().map(|s| s.previous().map(Stage::name)).collect();
        assert_eq!(previous, [None, Some("field"), Some("strategy"), Some("model"), Some("feature"), None]);
    }
}

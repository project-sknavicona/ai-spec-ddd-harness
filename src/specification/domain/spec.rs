//! 集約 Spec：spec/ の仕様の全体。

use std::collections::{BTreeMap, BTreeSet};

use super::builtin_law::laws_matching;
use super::change::{Change, Decision, Observation};
use super::context_map::{ContextMap, Glossary};
use super::document::{Document, DocumentReader};
use super::feature::Feature;
use super::field::Field;
use super::flow::Flow;
use super::harness::Harness;
use super::identifier::{is_number_only, number_part};
use super::model::Model;
use super::position::{Position, Positions, Problem};
use super::project_files::ProjectFiles;
use super::principle::{PRINCIPLES_FILE, Principle, PrincipleId, Principles};
use super::project_law::{Laws, Polestars};
use super::published::{EXTERNAL_DIR, PublishedEvent, Snapshot, is_snapshot_path};
use super::record_place;
use super::refresh_workflow::refresh_workflow;
use super::story::Story;
use super::target::{Operations, Quality, Target};
use crate::foundation::domain::path::match_glob;

/// spec/ の仕様の全体。どのファイルも、読めなければ None か、一覧に入らない。
#[derive(Debug, Clone, Default)]
pub struct Spec {
    pub harness: Option<Document<Harness>>,
    pub field: Option<Document<Field>>,
    pub context_map: Option<Document<ContextMap>>,
    pub glossary: Option<Document<Glossary>>,
    pub quality: Option<Document<Quality>>,
    pub operations: Option<Document<Operations>>,
    pub models: Vec<Document<Model>>,
    pub flows: Vec<Document<Flow>>,
    pub features: Vec<Document<Feature>>,
    pub laws: Option<Document<Laws>>,
    pub polestars: Option<Document<Polestars>>,
    pub changes: Vec<Document<Change>>,
    pub observations: Vec<Document<Observation>>,
    pub stories: Vec<Document<Story>>,
    /// 原則。ファイルが無いか、読めなければ None
    pub principles: Option<Document<Principles>>,
    /// 原則のファイルがあるのに、YAML として読めない
    pub principles_unreadable: bool,
    /// 設計判断（ADR）のうち、先頭に YAML のあるもの。content は、ADR のファイル全体
    pub decisions: Vec<Document<Decision>>,
    /// 外部の仕様書のコピー。キーはコピーのパス。保存場所の誤ったパスは読まないので、入らない
    pub snapshots: BTreeMap<String, Snapshot>,
    /// 外部のコピーを更新するワークフローのパス。無ければ None
    pub refresh_workflow: Option<String>,
    /// format が無いので読まなかったファイル（形を決める前に書かれた quality.yaml・operations.yaml）。未観測になる
    pub unformatted: Vec<String>,
    /// 手本コードのうち、ファイルが無いもののパス
    pub missing_polestars: BTreeSet<String>,
    /// ID と名前を持つ要素の位置
    pub positions: Positions,
}

/// YAML を置いてよい場所。ここに無い YAML は、検査されないまま残らないように誤りにする。
const KNOWN_PLACES: &[&str] = &[
    "spec/harness.yaml",
    "spec/field.yaml",
    "spec/strategic/context-map.yaml",
    "spec/strategic/glossary.yaml",
    "spec/strategic/quality.yaml",
    "spec/contexts/*/model.yaml",
    "spec/flows/FLOW-*.yaml",
    "spec/features/FEAT-*.yaml",
    "spec/laws.yaml",
    "spec/polestars.yaml",
    "spec/operations.yaml",
    "spec/observations/OBS-*.yaml",
    "spec/changes/CHG-*.yaml",
    "spec/stories/STORY-*.yaml",
    "spec/principles.yaml",
];

impl Spec {
    /// 仕様をすべて読む。誤りは、読んだファイルの順・見つけた順に返す。ID や参照の誤りは
    /// [`check_references`](super::reference_check::check_references) が調べる。
    pub fn read(files: &dyn ProjectFiles) -> (Spec, Vec<Problem>) {
        let mut reader = DocumentReader::new(files);
        let mut unformatted = vec![];
        // 構造体の項目は、書いた順に読む。この順が、誤りの並びになる
        let mut spec = Spec {
            harness: reader.required("spec/harness.yaml", "harness"),
            field: reader.required("spec/field.yaml", "field"),
            context_map: reader.required("spec/strategic/context-map.yaml", "context-map"),
            glossary: reader.optional("spec/strategic/glossary.yaml", "glossary"),
            laws: reader.optional("spec/laws.yaml", "laws"),
            polestars: reader.optional("spec/polestars.yaml", "polestars"),
            models: reader.all("spec/contexts/*/model.yaml", "model"),
            flows: reader.all("spec/flows/FLOW-*.yaml", "flow"),
            features: reader.all("spec/features/FEAT-*.yaml", "feature"),
            changes: reader.all("spec/changes/CHG-*.yaml", "change"),
            observations: reader.all("spec/observations/OBS-*.yaml", "observation"),
            stories: reader.all("spec/stories/STORY-*.yaml", "story"),
            principles: reader.optional(PRINCIPLES_FILE, "principles"),
            decisions: files.matching("spec/decisions/ADR-*.md").iter().filter_map(|path| reader.front_matter(path, "decision")).collect(),
            quality: reader.formatted("spec/strategic/quality.yaml", "quality", &mut unformatted),
            operations: reader.formatted("spec/operations.yaml", "operations", &mut unformatted),
            ..Spec::default()
        };
        for path in unknown_yaml(files) {
            reader.add(&path, 0, "決まった置き場所でない YAML です。検査されません（置き場所は 02 の「ファイルの置き方」）".into());
        }
        spec.principles_unreadable = spec.principles.is_none() && files.exists(PRINCIPLES_FILE);
        spec.unformatted = unformatted;
        spec.snapshots = spec.read_snapshots(files);
        spec.missing_polestars = spec.read_missing_polestars(files);
        spec.refresh_workflow = refresh_workflow(files);
        spec.positions = reader.positions;
        (spec, reader.problems)
    }

    fn read_snapshots(&self, files: &dyn ProjectFiles) -> BTreeMap<String, Snapshot> {
        let contexts = self.context_map.iter().flat_map(|cm| &cm.value.contexts);
        let paths = contexts.filter_map(|c| c.external.as_ref()).map(|e| &e.snapshot).filter(|path| is_snapshot_path(path));
        paths.map(|path| (path.clone(), Snapshot::of(files.read(path).ok().as_deref()))).collect()
    }

    fn read_missing_polestars(&self, files: &dyn ProjectFiles) -> BTreeSet<String> {
        let paths = self.polestars.iter().flat_map(|p| &p.value.polestars).map(|p| &p.path);
        paths.filter(|path| !path.is_empty() && !files.exists(path)).cloned().collect()
    }

    /// 渡された ID に当たるストーリー（ファイルの順）。ID の全体が一致するものを先に探し、無ければ、番号だけの ID を
    /// 番号の部分と比べる。番号は重複しない決まりだが、重複した案件では 2 つ以上になる。
    pub fn stories_of(&self, id: &str) -> Vec<&Story> {
        let matching = |is_hit: &dyn Fn(&Story) -> bool| self.stories.iter().map(|s| &s.value).filter(|s| is_hit(s)).collect();
        let exact: Vec<&Story> = matching(&|story| story.id == id);
        if exact.is_empty() && is_number_only(id) { matching(&|story| number_part(&story.id) == id) } else { exact }
    }

    /// 原則のファイルに書いてある原則の ID（書いた順）。
    pub fn principle_ids(&self) -> Vec<PrincipleId> {
        let declared = self.principles.iter().flat_map(|d| &d.value.principles);
        declared.map(Principle::principle_id).collect()
    }

    /// 目標（品質の目標と運用の項目）を、書いてあるファイルと一緒に、ファイル・並びの順で返す。
    pub fn targets(&self) -> impl Iterator<Item = (&str, &Target)> {
        let goals = self.quality.iter().flat_map(|q| q.value.goals.iter().map(|t| (q.path.as_str(), t)));
        let items = self.operations.iter().flat_map(|o| o.value.items.iter().map(|t| (o.path.as_str(), t)));
        goals.chain(items)
    }

    /// 使っている外部の公開契約の名前と、それを使うコンテキスト（書いた順）。
    /// field.yaml の external_contracts と、context-map.yaml の external（使うのは、関係の下流）から集める。
    pub fn used_contracts(&self) -> Vec<(&str, Vec<&str>)> {
        let declared = self.field.iter().flat_map(|f| f.value.external_contracts.iter().flatten());
        let mut contracts: Vec<(&str, Vec<&str>)> = declared.map(|c| (c.name.as_str(), strs(&c.contexts))).collect();
        for map in self.context_map.iter().map(|m| &m.value) {
            for external in map.contexts.iter().filter(|c| c.external.is_some()) {
                let users = map.relations.iter().filter(|r| r.upstream == external.name).map(|r| r.downstream.as_str());
                contracts.push((&external.name, users.collect()));
            }
        }
        contracts
    }

    /// 公開契約の名前と、関わるコンテキスト。使っている外部のものの後に、この案件が公開しているものを並べる。
    pub fn contracts(&self) -> Vec<(&str, Vec<&str>)> {
        let public = self.context_map.iter().flat_map(|m| m.value.public_contracts.iter().flatten());
        self.used_contracts().into_iter().chain(public.map(|c| (c.name.as_str(), strs(&c.contexts)))).collect()
    }

    pub fn has_contract(&self, name: &str) -> bool {
        self.contracts().iter().any(|(known, _)| *known == name)
    }

    /// 要素（ID か名前）が仕様にあるか。名前は、集約・値オブジェクト・イベント・操作・コンテキスト・方針と、
    /// `コンテキスト.名前` の形（集約・値オブジェクト・イベント）で書ける。公開契約は含まない。
    pub fn has_element(&self, element: &str) -> bool {
        let named = element.split_once('.');
        self.positions.of_element(element).is_some()
            || self.models.iter().map(|m| &m.value).any(|m| {
                m.policies.iter().any(|p| p.name == element)
                    || named.is_some_and(|(context, name)| context == m.context && m.has_named(name))
            })
    }

    /// 要素か公開契約が書かれた仕様のファイル。無ければ None。
    pub fn file_of(&self, element: &str) -> Option<&str> {
        self.positions.of_element(element).or_else(|| self.positions.of_contract(element)).map(|at| at.file.as_str())
    }

    /// ID の要素の位置。分からなければ、ファイルだけの位置にする。
    pub fn position_of_id(&self, id: &str, file: &str) -> Position {
        self.positions.of_id(id).cloned().unwrap_or_else(|| Position::file_only(file))
    }

    /// 名前の要素の位置。そのファイルの中、ほかのファイル、ファイルだけの位置の順に探す。
    pub fn position_of_name(&self, kind: &str, name: &str, file: &str) -> Position {
        let found = self.positions.of_name_in(kind, name, file).or_else(|| self.positions.of_name(kind, name));
        found.cloned().unwrap_or_else(|| Position::file_only(file))
    }

    /// 検査範囲が選んだ法則。組み込みは法則の ID、案件の法則は `project/<ID>`。
    pub fn selected_laws(&self) -> BTreeSet<String> {
        let patterns = self.field.iter().flat_map(|f| &f.value.laws);
        patterns.flat_map(|pattern| self.laws_matching(pattern)).collect()
    }

    /// 検査範囲の `laws` の 1 つに当たる法則。
    pub fn laws_matching(&self, pattern: &str) -> Vec<String> {
        laws_matching(pattern, self.laws.as_ref().map(|l| &l.value))
    }

    /// 外部のコピーから読んだ、相手が公開するイベント。コピーが model.yaml でなければ None。
    pub fn events_in_snapshot(&self, path: &str) -> Option<&[PublishedEvent]> {
        self.snapshots.get(path)?.events.as_deref()
    }
}

fn strs(items: &[String]) -> Vec<&str> {
    items.iter().map(String::as_str).collect()
}

fn unknown_yaml(files: &dyn ProjectFiles) -> Vec<String> {
    let is_yaml = |path: &String| path.ends_with(".yaml") || path.ends_with(".yml");
    let is_known = |path: &String| path.starts_with(EXTERNAL_DIR) || record_place::is_record_file(path) || KNOWN_PLACES.iter().any(|place| match_glob(place, path));
    let mut unknown: Vec<String> = files.under("spec").into_iter().filter(|path| is_yaml(path) && !is_known(path)).collect();
    unknown.sort();
    unknown
}

//! 資料に出す、今の案件。要求のたびに作り、仕様・記録・受領証・デモを、要るときに 1 回だけ読む（方針 ShowOnly）。

use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::LazyLock;

use regex::Regex;

use super::demo::all_scripts;
use super::explain::{Confirmations, collect, stage_material};
use super::explain_base::baseline;
use crate::attestation::application::receipts::{current_receipt, latest_receipt};
use crate::attestation::domain::current_receipt::CurrentReceipt;
use crate::attestation::domain::receipt::Receipt;
use crate::foundation::domain::path::base;
use crate::foundation::infrastructure::files::join;
use crate::foundation::infrastructure::{clock, git};
use crate::showcase::domain::change_stories::stories_of_change;
use crate::showcase::domain::demo_place::html_of;
use crate::showcase::domain::demo_shelf::ListedDemo;
use crate::showcase::domain::demo_source::load_script;
use crate::showcase::domain::figure_speech::Reading;
use crate::showcase::domain::materials::{Baseline, Materials, StageMaterial, result_of};
use crate::specification::application::load::{LoadedSpec, NoSpec, load};
use crate::specification::domain::bundle::BundleName;
use crate::specification::domain::identifier::WRITTEN_NUMBER_PATTERN;

/// コミットの ID を画面に出す長さ。
const SHOWN_COMMIT: usize = 12;

/// 資料が、判定と審査・承認から受け取るもの。1 回の要求の間だけ使う。
pub trait ExplainInputs: Confirmations {
    /// 変更要求の影響範囲に入る、仕様の要素の ID。
    fn impacted(&self, loaded: &LoadedSpec, change: &str) -> BTreeSet<String>;
}

/// 要求 1 回分の [`ExplainInputs`] を作る。判定の結果を、次の要求に使い回さないため。
pub type InputsSource<'a> = &'a (dyn Fn() -> Box<dyn ExplainInputs> + Sync);

/// テストの結果と、それがいつのものか。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TestResults {
    /// 受入基準の ID と、結果の名前
    pub results: BTreeMap<String, String>,
    pub time: ResultsTime,
}

/// テストの結果が、いつの内容のものか。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ResultsTime {
    /// 今のコミット
    Current,
    /// 今のコミット。ただし、コミットしていない変更があった
    Uncommitted,
    /// 以前のコミット
    Earlier { commit: String, at: String },
    /// 受領証が無い
    #[default]
    Never,
}

/// 案件が、いつのものか。分からないものは空。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectMoment {
    pub at: String,
    pub commit: String,
    pub branch: String,
    /// 仕様に、コミットしていない変更があるか
    pub is_dirty: bool,
    /// 今のコミットの受領証があるか
    pub is_tested: bool,
}

/// 要求 1 回分の案件。
pub struct ViewedProject {
    pub loaded: LoadedSpec,
    inputs: Box<dyn ExplainInputs>,
    /// 音声の読み。サーバーが、最初に使ったときのものを持ち続ける
    readings: Vec<Reading>,
    receipt: OnceCell<CurrentReceipt>,
    summary: OnceCell<Materials>,
    materials: OnceCell<Materials>,
    /// 見比べる基点。同じ工程の全文のページごとに、git から取り出し直さない
    baselines: RefCell<BTreeMap<String, SharedBaseline>>,
}

/// 見比べる基点。比べるものが無ければ Ok(None)、取り出せなければ、その理由。
pub type SharedBaseline = Result<Option<Rc<Baseline>>, String>;

impl ViewedProject {
    pub fn open(root: &Path, inputs: InputsSource, readings: &[Reading]) -> Result<ViewedProject, NoSpec> {
        Ok(ViewedProject {
            loaded: load(root)?,
            inputs: inputs(),
            readings: readings.to_vec(),
            receipt: OnceCell::new(),
            summary: OnceCell::new(),
            materials: OnceCell::new(),
            baselines: RefCell::default(),
        })
    }

    fn receipt(&self) -> &CurrentReceipt {
        self.receipt.get_or_init(|| current_receipt(&self.loaded.root))
    }

    /// 仕様と確認の状態だけの材料。要望とデモのページは、判定をせずにこれだけで作る。
    pub fn summary(&self) -> &Materials {
        self.summary.get_or_init(|| Materials {
            spec: self.loaded.spec.clone(),
            signoffs: self.inputs.signoffs(&self.loaded),
            readings: self.readings.clone(),
            ..Materials::default()
        })
    }

    /// 設計資料のすべての材料。資料を作れない工程成果物は、入れない。
    pub fn materials(&self) -> &Materials {
        self.materials.get_or_init(|| {
            let collected = collect(&self.loaded, self.receipt(), &*self.inputs);
            Materials { readings: self.readings.clone(), ..collected.materials }
        })
    }

    /// 工程成果物の材料。written は URL に書かれた名前。資料が無ければ、その理由。
    pub fn stage(&self, written: &str) -> Result<Cow<'_, StageMaterial>, String> {
        let name = BundleName::parse(written)?;
        if let Some(stage) = self.materials().stage(&name) {
            return Ok(Cow::Borrowed(stage));
        }
        stage_material(&self.loaded, &name, self.receipt(), &*self.inputs).map(Cow::Owned)
    }

    /// 見比べる基点。
    pub fn baseline(&self, stage: &StageMaterial) -> SharedBaseline {
        let name = stage.name.to_string();
        if let Some(found) = self.baselines.borrow().get(&name) {
            return found.clone();
        }
        let made = baseline(&self.loaded, self.materials(), stage, &*self.inputs).map(|base| base.map(Rc::new));
        self.baselines.borrow_mut().insert(name, made.clone());
        made
    }

    /// 画面に出すテストの結果。今のコミットの受領証が無ければ、いちばん新しい受領証のもの。
    pub fn test_results(&self) -> TestResults {
        if let Some(receipt) = self.receipt().receipt() {
            let time = if receipt.dirty { ResultsTime::Uncommitted } else { ResultsTime::Current };
            return TestResults { results: self.results_in(receipt), time };
        }
        let Some(latest) = latest_receipt(&self.loaded.root) else { return TestResults::default() };
        TestResults { results: self.results_in(&latest), time: ResultsTime::Earlier { commit: latest.commit, at: latest.at } }
    }

    fn results_in(&self, receipt: &Receipt) -> BTreeMap<String, String> {
        let acceptances = self.loaded.spec.features.iter().flat_map(|feature| &feature.value.acceptance);
        acceptances.filter_map(|a| Some((a.id.clone(), result_of(receipt, &a.id)?.to_string()))).collect()
    }

    /// 案件の台本のデモ。台本の名前の順。
    pub fn demos(&self) -> Vec<ListedDemo> {
        all_scripts(&self.loaded.root).iter().map(|path| self.demo(path)).collect()
    }

    fn demo(&self, path: &str) -> ListedDemo {
        let root = &self.loaded.root;
        let name = base(path).trim_end_matches(".yaml");
        let Ok(source) = load_script(&self.loaded.files(), path) else { return ListedDemo::broken(name) };
        let mut demo = ListedDemo::of(name, source.script, join(root, &html_of(path)).exists());
        if demo.date.is_empty() && demo.shows_date() {
            demo.date = git::first_commit_date(root, path).unwrap_or_default();
        }
        demo
    }

    /// 変更要求の ID と、影響するストーリーの ID。
    pub fn changed_stories(&self) -> Vec<(String, Vec<String>)> {
        let spec = &self.loaded.spec;
        let stories = |id: &String| stories_of_change(spec, id, &self.inputs.impacted(&self.loaded, id));
        spec.changes.iter().map(|change| (change.value.id.clone(), stories(&change.value.id))).collect()
    }

    /// 設計判断の記録の ID。仕様にあるものと、機能仕様・戦術設計・流れの文が挙げているもの。
    pub fn adr_ids(&self) -> BTreeSet<String> {
        static ADR: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("ADR-{WRITTEN_NUMBER_PATTERN}(?:-[A-Z][A-Z0-9]*)*")).expect("ADR の正規表現は正しい"));
        let spec = &self.loaded.spec;
        let features = spec.features.iter().map(|feature| feature.text());
        let texts = features.chain(spec.models.iter().map(|model| model.text())).chain(spec.flows.iter().map(|flow| flow.text()));
        let mut ids: BTreeSet<String> = spec.decisions.iter().map(|decision| decision.value.id.clone()).collect();
        ids.extend(texts.flat_map(|text| ADR.find_iter(&text).map(|found| found.as_str().to_string()).collect::<Vec<_>>()));
        ids
    }

    /// 今の案件のコミットと日時。
    pub fn moment(&self) -> ProjectMoment {
        let root = &self.loaded.root;
        let branch = git::run(root, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default().trim().to_string();
        ProjectMoment {
            at: clock::now_rfc3339(),
            commit: git::head(root).chars().take(SHOWN_COMMIT).collect(),
            // ブランチの無い状態では、git は HEAD と答える
            branch: if branch == "HEAD" { String::new() } else { branch },
            is_dirty: git::is_dirty(root, "spec"),
            is_tested: self.receipt().receipt().is_some(),
        }
    }
}

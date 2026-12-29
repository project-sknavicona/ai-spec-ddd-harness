//! 確認の資料の材料を集める。読むのは案件のファイルと git だけで、判定はしない。
//! 判定の結果と確認の記録は、[`Confirmations`] を通して confirmation から受け取る。

use std::collections::BTreeMap;
use std::path::Path;

use crate::attestation::application::receipts::latest_receipt;
use crate::attestation::domain::current_receipt::CurrentReceipt;
use crate::attestation::domain::receipt::Receipt;
use crate::foundation::infrastructure::files::{glob, join};
use crate::foundation::infrastructure::git;
use crate::observation::domain::source_files::VISUAL_DIR;
use crate::showcase::domain::figure_speech::{Reading, parse_readings};
use crate::showcase::domain::materials::{CompletionGuide, LaterCommit, Materials, PastResolution, ReviewRecord, Signoff, SourceText, StageMaterial, Verified};
use crate::specification::application::bundles;
use crate::specification::application::load::LoadedSpec;
use crate::specification::domain::bundle::{BundleName, Stage, bundle_names};
use crate::specification::domain::record_place::{DEMO_DIR, EXPLAIN_DIR};
use crate::verdict::domain::decision_point::DecisionPoint;
use crate::verdict::domain::environment_state::EnvironmentState;

/// 判定の結果と、審査・承認・レビューの記録を受け取る口。confirmation の値を、資料の型に直して渡す。
/// 基点の仕様にも使うので、どの仕様についてのものかを、引数で受け取る。
pub trait Confirmations {
    /// すべての工程成果物の、確認の状態。工程の順。
    fn signoffs(&self, loaded: &LoadedSpec) -> Vec<Signoff>;

    /// 環境契約の、環境ごとの状態。今日の日付を渡さないので、古さは確認しない。
    fn environment_states(&self, loaded: &LoadedSpec) -> Vec<EnvironmentState>;

    /// 審査・承認を、AI の合議に任せているか。
    fn is_delegated(&self, loaded: &LoadedSpec) -> bool;

    /// AI に任せた作業の、人の承諾。見る人は、git の設定のメールアドレスで決める。
    fn completion_guide(&self, loaded: &LoadedSpec) -> CompletionGuide;

    /// 工程成果物の要判断事項。求められなければ、その理由。
    fn decision_points(&self, loaded: &LoadedSpec, bundle: &BundleName) -> Result<Vec<DecisionPoint>, String>;

    /// 要判断事項への、前の対処。古い順。
    fn resolutions(&self, loaded: &LoadedSpec, bundle: &BundleName) -> Vec<PastResolution>;

    /// 実装と検証の、AI レビューの記録。
    fn review(&self, loaded: &LoadedSpec) -> Option<ReviewRecord>;

    /// 古い受領証に、受入基準とテストの結び付きを補う。結び付きがあれば何もしない。
    fn fill_links(&self, loaded: &LoadedSpec, receipt: &mut Receipt);
}

/// 集めた材料と、資料を作れない工程成果物。
#[derive(Debug, Clone, Default)]
pub struct Collected {
    pub materials: Materials,
    /// 資料を作れない工程成果物と、その理由
    pub failures: Vec<(BundleName, String)>,
}

/// 案件の材料を集める。receipt は、今のコミットの受領証。
pub fn collect(loaded: &LoadedSpec, receipt: &CurrentReceipt, confirmations: &dyn Confirmations) -> Collected {
    let mut collected = Collected::default();
    let materials = &mut collected.materials;
    materials.spec = loaded.spec.clone();
    materials.signoffs = confirmations.signoffs(loaded);
    materials.environments = confirmations.environment_states(loaded);
    materials.delegated = confirmations.is_delegated(loaded);
    materials.completion = confirmations.completion_guide(loaded);
    materials.readings = readings(&loaded.root);
    materials.visual_files = visual_files(&loaded.root);
    for name in bundle_names(&loaded.spec) {
        match stage_material(loaded, &name, receipt, confirmations) {
            Ok(stage) => {
                if let Some(shown) = stage.verified.as_ref().and_then(Verified::shown_receipt) {
                    materials.test_sources = test_sources(loaded, shown);
                }
                materials.stages.push(stage);
            }
            Err(reason) => collected.failures.push((name, reason)),
        }
    }
    collected
}

/// 工程成果物 1 つの材料。機能仕様が 1 つも無いときの feature のように、一覧に出ない工程成果物でも作る。作れなければ、その理由。
pub fn stage_material(
    loaded: &LoadedSpec,
    name: &BundleName,
    receipt: &CurrentReceipt,
    confirmations: &dyn Confirmations,
) -> Result<StageMaterial, String> {
    let files = stage_files(loaded, name)?;
    let points = confirmations.decision_points(loaded, name)?;
    let verified = (name.stage() == Stage::Verify).then(|| verified(loaded, receipt, confirmations));
    Ok(StageMaterial { name: name.clone(), points, files, verified, resolutions: confirmations.resolutions(loaded, name) })
}

/// 工程成果物のファイルの中身。1 つでも読めなければ、その理由。
fn stage_files(loaded: &LoadedSpec, name: &BundleName) -> Result<Vec<SourceText>, String> {
    // ID を書いていない変更要求は、名前として読めない
    BundleName::parse(&name.to_string())?;
    let read = |path: String| match std::fs::read_to_string(join(&loaded.root, &path)) {
        Ok(text) => Ok(SourceText { path, text }),
        Err(reason) => Err(format!("{path} を読めません: {reason}")),
    };
    bundles::collect(loaded, name)?.files.into_iter().map(read).collect()
}

/// 案件で決めた、読み上げの読み。
pub fn readings(root: &Path) -> Vec<Reading> {
    let file = join(root, EXPLAIN_DIR).join("readings.yaml");
    parse_readings(&std::fs::read_to_string(file).unwrap_or_default())
}

/// AI の目視の記録のファイル。読めないファイルは、空のものとして出す。
pub fn visual_files(root: &Path) -> Vec<SourceText> {
    let read = |path: String| SourceText { text: std::fs::read_to_string(join(root, &path)).unwrap_or_default(), path };
    glob(root, &format!("{VISUAL_DIR}/*.ndjson")).into_iter().map(read).collect()
}

/// 受領証に書いてあるテストのファイル。今の中身を読む。
pub(super) fn test_sources(loaded: &LoadedSpec, receipt: &Receipt) -> BTreeMap<String, String> {
    let mut sources = BTreeMap::new();
    for path in receipt.sources.values() {
        if !sources.contains_key(path)
            && let Ok(text) = std::fs::read_to_string(join(&loaded.root, path))
        {
            sources.insert(path.clone(), text);
        }
    }
    sources
}

/// 検証の結果。今のコミットの受領証が無ければ、無い理由と、いちばん新しい受領証。
fn verified(loaded: &LoadedSpec, current: &CurrentReceipt, confirmations: &dyn Confirmations) -> Verified {
    let root = &loaded.root;
    let mut verified = Verified { head: git::head(root), review: confirmations.review(loaded), ..Verified::default() };
    match current.found() {
        Some(found) => {
            verified.receipt = Some(linked(loaded, &found.receipt, confirmations));
            verified.commit = found.commit.clone();
            if found.commit != verified.head {
                verified.later = later_commits(root, &found.commit);
            }
        }
        None => {
            verified.missing = current.missing().map(|reason| reason.to_string()).unwrap_or_default();
            verified.latest = latest_receipt(root).map(|receipt| linked(loaded, &receipt, confirmations));
        }
    }
    verified
}

/// 受入基準とテストの結び付きを補った受領証。
fn linked(loaded: &LoadedSpec, receipt: &Receipt, confirmations: &dyn Confirmations) -> Receipt {
    let mut receipt = receipt.clone();
    confirmations.fill_links(loaded, &mut receipt);
    receipt
}

/// commit より後のコミットと、変えたファイル。新しい順。
fn later_commits(root: &Path, commit: &str) -> Vec<LaterCommit> {
    // 日本語のパスを引用符で囲まずに受け取る。区切りは、題に入らない制御文字にする
    let range = format!("{commit}..HEAD");
    let log = git::run(root, &["-c", "core.quotepath=false", "log", "--relative", "--format=%x01%h%x02%s", "--name-only", &range]);
    let parse = |entry: &str| {
        let mut lines = entry.lines();
        let (id, subject) = lines.next().unwrap_or("").split_once('\u{2}').unwrap_or_default();
        LaterCommit { id: id.into(), subject: subject.into(), files: lines.filter(|line| !line.trim().is_empty()).map(str::to_string).collect() }
    };
    log.unwrap_or_default().split('\u{1}').filter(|entry| !entry.trim().is_empty()).map(parse).collect()
}

/// git に入っている音声。音声は作り直せるので、git に入れない。
pub fn tracked_audio(root: &Path) -> Vec<String> {
    let folders = [format!("{EXPLAIN_DIR}/audio"), format!("{DEMO_DIR}/audio")];
    let listed = git::run(root, &["ls-files", "-z", "--", &folders[0], &folders[1]]).unwrap_or_default();
    listed.split('\0').filter(|path| path.ends_with(".wav") || path.ends_with(".mp3")).map(str::to_string).collect()
}

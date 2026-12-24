//! 見比べる基点の材料を作る。人が、前回から変わった所だけを読み直せるようにする。

use std::path::{Component, Path};

use super::explain::{Confirmations, readings, test_sources};
use crate::foundation::infrastructure::files::{join, write};
use crate::foundation::infrastructure::git::{self, ExportError};
use crate::foundation::infrastructure::temp_dir::TempDir;
use crate::showcase::domain::materials::{Baseline, Materials, SignoffRecord, SourceText, StageMaterial, Verified};
use crate::specification::application::load::{LoadedSpec, load};
use crate::specification::domain::bundle::{BundleName, Stage};
use crate::specification::domain::project_files::ProjectFiles;
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::confirmed::SignoffStatus;

/// 工程成果物の基点。reference があればそのコミット。無ければ、失効した工程は前回の記録の内容、変更要求は書く前のコミット。
/// 比べるものが無ければ Ok(None)。指定したコミットを読めなければ、その理由。
pub fn baseline(
    loaded: &LoadedSpec,
    given: &Materials,
    stage: &StageMaterial,
    reference: Option<&str>,
    confirmations: &dyn Confirmations,
) -> Result<Option<Baseline>, String> {
    let make = |base: LoadedSpec, label: String| Baseline {
        materials: Materials {
            signoffs: confirmations.signoffs(&base),
            delegated: confirmations.is_delegated(&base),
            // 読みとテストのコードも、基点にあるものだけを使う。前回の記録から作った基点には、どちらも無い
            readings: readings(&base.root),
            test_sources: stage.verified.as_ref().and_then(Verified::shown_receipt).map(|receipt| test_sources(&base, receipt)).unwrap_or_default(),
            spec: base.spec.clone(),
            ..Materials::default()
        },
        // 見比べるのは仕様の内容なので、要判断事項は入れず、検証の結果は今のものを使う
        stage: StageMaterial { points: vec![], resolutions: vec![], files: files_in(&base, stage), ..stage.clone() },
        label,
    };
    if reference.is_none()
        && let Some((folder, label)) = recorded_folder(loaded, given, stage)
    {
        return Ok(load(folder.path()).ok().map(|base| make(base, label)));
    }
    let Some(commit) = reference.map(str::to_string).or_else(|| commit_before_change(&loaded.root, &loaded.spec, &stage.name)) else {
        return Ok(None);
    };
    let folder = git::export_tree(&loaded.root, &commit).map_err(|failed| match failed {
        ExportError::Git(reason) => format!("基点 {commit} を git から取り出せません: {reason}"),
        ExportError::Other(reason) => reason,
    })?;
    let base = load(folder.path()).map_err(|reason| format!("基点 {commit} の仕様を読めません: {reason}"))?;
    Ok(Some(make(base, commit)))
}

/// 基点の仕様にある、同じ工程成果物のファイル。基点に無いものは除く。
fn files_in(base: &LoadedSpec, stage: &StageMaterial) -> Vec<SourceText> {
    let read = |file: &SourceText| std::fs::read_to_string(join(&base.root, &file.path)).ok().map(|text| SourceText { path: file.path.clone(), text });
    stage.files.iter().filter_map(read).collect()
}

/// 前回の審査・承認のときの仕様を置いた一時フォルダーと、その説明。
/// 工程のファイルが変わっていないか、前回の内容を git から取り出せなければ None。
fn recorded_folder(loaded: &LoadedSpec, given: &Materials, stage: &StageMaterial) -> Option<(TempDir, String)> {
    let signoff = given.signoff(&stage.name)?;
    if signoff.state.status != SignoffStatus::Stale || signoff.state.changed.is_empty() {
        return None;
    }
    let record = signoff.record.as_ref()?;
    let folder = TempDir::new("sdh-record-").ok()?;
    let files = loaded.files();
    // 工程成果物のほかのファイルは、今のものを使う。記録の後に加えた工程成果物のファイルは、基点に無い
    let is_added = |path: &str| stage.has_file(path) && record.files.iter().all(|file| file.path != path);
    for path in files.under("spec").into_iter().filter(|path| !is_added(path)) {
        write(&join(folder.path(), &path), files.read(&path).ok()?).ok()?;
    }
    restore_recorded(&loaded.root, record, folder.path())?;
    Some((folder, format!("前回の{}（{}）の記録", record.kind.text(), record.at)))
}

/// 記録したときの内容を、folder に書く。1 つでも git から取り出せなければ None。
fn restore_recorded(root: &Path, record: &SignoffRecord, folder: &Path) -> Option<()> {
    for file in record.files.iter().filter(|file| is_spec_path(&file.path)) {
        let text = git::blob_text(root, file.digest.as_str())?;
        write(&join(folder, &file.path), text + "\n").ok()?;
    }
    Some(())
}

/// spec/ の下のファイルのパスか。記録は人が書き換えられるので、一時フォルダーの外に書かないように確かめる。
fn is_spec_path(path: &str) -> bool {
    path.starts_with("spec/") && !path.contains(['#', '\\']) && Path::new(path).components().all(|part| matches!(part, Component::Normal(_)))
}

/// 変更要求を書く前のコミット：変更要求のファイルを初めて入れたコミットの 1 つ前。まだコミットしていなければ、今のコミット。
fn commit_before_change(root: &Path, spec: &Spec, name: &BundleName) -> Option<String> {
    if name.stage() != Stage::Change {
        return None;
    }
    let path = &spec.changes.iter().rfind(|d| d.value.id == name.change())?.path;
    let added = git::run(root, &["log", "--diff-filter=A", "--format=%H", "--", path]).ok()?;
    let before = added.trim().lines().last().map_or_else(|| "HEAD".to_string(), |commit| format!("{commit}^"));
    git::commit_id(root, &before).ok()
}

//! 審査・承認の取り消し（sdh undo）。間違えて審査・承認したときに、いちばん新しい確かめから順に戻す。
//!
//! 審査・承認の記録は、工程成果物ごとに 1 つのファイルを上書きする形なので、記録そのものは前の記録を指さない。
//! 前の記録は git の履歴に残っているので、そこから取り出して戻す。1 回の確かめ（`sdh examine`・`sdh approve`）が書く記録
//! （まとめて確かめた前の工程の記録と、その工程の記録）は、同じ日時（`at`）を持つので、日時で 1 回の確かめを見分ける。
//! 新しい確かめから順に戻せば、確かめを重ねた順（鎖）を逆にたどることになり、途中の確かめだけが抜けることはない。

use super::resolution::{Resolutions, HOW_ACCEPTED, RESOLUTIONS_DIR};
use super::Record;
use crate::util::join;
use std::path::Path;
use std::process::Command;

const RECORD_DIRS: &[&str] = &["spec/examinations", "spec/approvals"];

/// 戻す記録のファイル 1 つ。
#[derive(Debug, Clone)]
pub struct UndoFile {
    pub path: String,
    pub current: Record,
    /// 戻す先（git の履歴にある前の記録の中身と、その記録）。無ければ、記録を消す
    pub previous: Option<(Vec<u8>, Record)>,
}

/// 1 回の確かめを取り消す計画。
#[derive(Debug, Clone)]
pub struct UndoPlan {
    pub at: String,
    pub by: String,
    pub files: Vec<UndoFile>,
    /// その確かめで残した「そのまま認めた」対処（置き場所と件数）
    pub resolutions: Vec<(String, usize)>,
}

fn read_record(root: &Path, rel: &str) -> Result<Record, String> {
    let b = std::fs::read(join(root, rel)).map_err(|e| format!("{rel} を読めません: {e}"))?;
    crate::yaml::from_str(&String::from_utf8_lossy(&b)).map_err(|e| format!("{rel} を読めません: {e}"))
}

fn yaml_files(root: &Path, dir: &str) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(join(root, dir)) else { return vec![] };
    let mut v: Vec<String> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".yaml"))
        .map(|n| format!("{dir}/{n}"))
        .collect();
    v.sort();
    v
}

/// コミット rev にあるファイルの中身（バイト列そのまま）。無ければ None。
fn git_file(root: &Path, rev: &str, rel: &str) -> Result<Option<Vec<u8>>, String> {
    let spec = format!("{rev}:./{rel}"); // ./ を付けると、リポジトリの最上位ではなく root からのパスになる
    let exists = Command::new("git").arg("-C").arg(root).args(["cat-file", "-e", &spec]).output().map_err(|e| e.to_string())?;
    if !exists.status.success() {
        return Ok(None);
    }
    let out = Command::new("git").arg("-C").arg(root).args(["cat-file", "-p", &spec]).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(Some(out.stdout))
}

/// 今の記録の前の記録を、git の履歴から探す。履歴に前の記録が無ければ None（記録を消す）。
/// 今の記録とバイト列が同じ版（今の記録をコミットした版）を飛ばし、その前の版を前の記録とする。
/// 日時は秒までなので、日時ではなく中身で見分ける。
/// 今の記録が、前に取り消して戻したものなら、履歴に何度も現れる（記録した版と、戻した版）。
/// そのときは、いちばん古く現れた版（記録した版）の前を見る。新しい版を見ると、取り消した記録に戻ってしまうため。
fn previous_record(root: &Path, rel: &str) -> Result<Option<(Vec<u8>, Record)>, String> {
    let now = std::fs::read(join(root, rel)).map_err(|e| format!("{rel} を読めません: {e}"))?;
    let log = crate::gitx::run(root, &["log", "--format=%H", "--", rel]).map_err(|e| format!("git から {rel} の履歴を読めません: {e}"))?;
    // 新しい順の版（そのコミットで消えていれば None）
    let mut versions = vec![];
    for c in log.lines().map(str::trim).filter(|l| !l.is_empty()) {
        versions.push((c.to_string(), git_file(root, c, rel)?));
    }
    let start = versions.iter().rposition(|(_, b)| b.as_deref().is_some_and(|b| crate::gitx::same_text(b, &now))).map_or(0, |i| i + 1);
    match versions.get(start) {
        Some((c, Some(b))) => {
            let r: Record = crate::yaml::from_str(&String::from_utf8_lossy(b)).map_err(|e| format!("{c} の {rel} を読めません: {e}"))?;
            Ok(Some((b.clone(), r)))
        }
        None if crate::gitx::run(root, &["rev-parse", "--is-shallow-repository"]).is_ok_and(|x| x.trim() == "true") => {
            Err(format!("git の履歴が途中までしか無い（浅い clone）ので、{rel} の前の記録があるかを確認できません。git fetch --unshallow で全部の履歴を取ってから、やり直してください"))
        }
        // 履歴の始まりか、そのコミットで消えていた：前の記録は無い
        _ => Ok(None),
    }
}

fn is_signoff_resolution(r: &super::Resolution, at: &str) -> bool {
    r.at == at && r.how == HOW_ACCEPTED && (r.via == "examine" || r.via == "approve")
}

/// いちばん新しい確かめを取り消す計画を作る。記録が 1 つも無ければ None。
pub fn plan_undo(root: &Path) -> Result<Option<UndoPlan>, String> {
    let mut recs = vec![];
    for d in RECORD_DIRS {
        for rel in yaml_files(root, d) {
            let r = read_record(root, &rel)?;
            recs.push((rel, r));
        }
    }
    let time = |r: &Record| chrono::DateTime::parse_from_rfc3339(&r.at).ok();
    let Some((_, newest)) = recs.iter().max_by_key(|(_, r)| (time(r), r.at.clone())) else { return Ok(None) };
    let at = newest.at.clone();
    let by = newest.by.clone();
    if crate::gitx::run(root, &["rev-parse", "--git-dir"]).is_err() {
        return Err("git のリポジトリではないので、前の記録を取り出せません".into());
    }
    let mut files = vec![];
    for (rel, r) in recs.into_iter().filter(|(_, r)| r.at == at) {
        let previous = previous_record(root, &rel)?;
        files.push(UndoFile { path: rel, current: r, previous });
    }
    let mut resolutions = vec![];
    for rel in yaml_files(root, RESOLUTIONS_DIR) {
        let b = std::fs::read(join(root, &rel)).map_err(|e| format!("{rel} を読めません: {e}"))?;
        let r: Resolutions = crate::yaml::from_str(&String::from_utf8_lossy(&b)).map_err(|e| format!("{rel} を読めません: {e}"))?;
        let n = r.entries.iter().filter(|e| is_signoff_resolution(e, &at)).count();
        if n > 0 {
            resolutions.push((rel, n));
        }
    }
    Ok(Some(UndoPlan { at, by, files, resolutions }))
}

/// 計画のとおりに戻す。書いた・消したファイルを返す。
pub fn apply_undo(root: &Path, plan: &UndoPlan) -> Result<Vec<String>, String> {
    let mut done = vec![];
    for f in &plan.files {
        let abs = join(root, &f.path);
        match &f.previous {
            Some((b, _)) => std::fs::write(&abs, b).map_err(|e| e.to_string())?,
            None => std::fs::remove_file(&abs).map_err(|e| e.to_string())?,
        }
        done.push(f.path.clone());
    }
    for (rel, _) in &plan.resolutions {
        let abs = join(root, rel);
        let b = std::fs::read(&abs).map_err(|e| format!("{rel} を読めません: {e}"))?;
        let mut r: Resolutions = crate::yaml::from_str(&String::from_utf8_lossy(&b)).map_err(|e| format!("{rel} を読めません: {e}"))?;
        r.entries.retain(|e| !is_signoff_resolution(e, &plan.at));
        if r.entries.is_empty() {
            std::fs::remove_file(&abs).map_err(|e| e.to_string())?;
        } else {
            std::fs::write(&abs, crate::yaml::emit(&r.to_yaml())).map_err(|e| e.to_string())?;
        }
        done.push(rel.clone());
    }
    Ok(done)
}

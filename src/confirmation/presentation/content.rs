//! 確認する内容の表示：前回の確認からの差分か、ファイルの一覧と行数。

use std::collections::BTreeMap;
use std::path::Path;

use crate::confirmation::domain::line_diff::LineDiff;
use crate::confirmation::domain::principle::principle_of_entry;
use crate::confirmation::domain::signoff::RecordedFile;
use crate::foundation::infrastructure::{files, git};

/// ファイルごとに、previous（前回の記録）からの差分を文字にする。
/// statements は原則の番号と今の文。spec/principles.yaml に誤りがあって全部を読めないときは None。
pub fn content_text(root: &Path, current: &[RecordedFile], previous: &[RecordedFile], statements: Option<&BTreeMap<String, String>>) -> String {
    let previous: BTreeMap<&str, &str> = previous.iter().map(|f| (f.path.as_str(), f.blob.as_str())).collect();
    let shown = current.iter().map(|file| {
        let before = previous.get(file.path.as_str()).copied();
        match principle_of_entry(&file.path) {
            Some(id) => principle_text(file, before, statements.and_then(|all| all.get(id))),
            None => file_text(root, file, before),
        }
    });
    let is_dropped = |path: &&&str| principle_of_entry(path).is_some() && !current.iter().any(|f| f.path == **path);
    let reason = match statements {
        Some(_) => "原則を削除したか、参照する要求が無くなった",
        None => "spec/principles.yaml の誤りで、今の文を読めない",
    };
    let dropped = previous.keys().filter(is_dropped).map(|path| format!("  {path}（前回は参照していた原則。{reason}）\n"));
    shown.chain(dropped).collect()
}

/// 参照する原則の文の項目。
fn principle_text(file: &RecordedFile, previous: Option<&str>, statement: Option<&String>) -> String {
    let state = match previous {
        None => "前回の確認では参照していない",
        Some(blob) if blob == file.blob => "前回から変わっていない",
        Some(_) => "前回の確認の後に文が変わった",
    };
    let statement = statement.map(|text| format!("    今の文：{}\n", text.replace('\n', "\n    "))).unwrap_or_default();
    format!("  {}（参照する原則。{state}）\n{statement}", file.path)
}

fn file_text(root: &Path, file: &RecordedFile, previous: Option<&str>) -> String {
    let path = &file.path;
    if file.is_derived() {
        return format!("  {path}（受容した警告）\n");
    }
    let bytes = std::fs::read(files::join(root, path)).unwrap_or_default();
    let now = String::from_utf8_lossy(&bytes);
    match previous {
        None => format!("  {path}（{} 行。前回の確認に無いファイル）\n", now.matches('\n').count()),
        Some(blob) if blob == file.blob => format!("  {path}（前回から変わっていない）\n"),
        Some(blob) => match git::blob_text(root, blob) {
            None => format!("  {path}（変わった。前回の内容を git から取り出せないので、差分は示せない）\n"),
            Some(old) => {
                let diff = LineDiff::between(&old, now.trim_end_matches('\n'));
                let lines: String = diff.text.trim_end_matches('\n').split('\n').map(|line| format!("    {line}\n")).collect();
                format!("  {path}（+{} 行 / -{} 行）\n{lines}", diff.added, diff.removed)
            }
        },
    }
}

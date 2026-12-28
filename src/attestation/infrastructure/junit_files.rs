//! テストのコマンドが書いた JUnit の XML。

use std::path::Path;
use std::time::SystemTime;

use crate::attestation::domain::test_output::{TestReport, junit};
use crate::foundation::infrastructure::files;

/// パターンに当てはまる XML のうち、since 以降に書かれたものを読む。前の実行で書かれた古い結果は使わない。
/// パターンは、案件のルートからの相対パス。先頭の / は無視し、** は使えない。
/// 結果と、読んだファイルのパスを返す。
pub fn read_since(root: &Path, patterns: &[String], since: SystemTime) -> Result<(TestReport, Vec<String>), String> {
    let mut report = TestReport::default();
    let mut read = vec![];
    for path in patterns.iter().flat_map(|pattern| files::glob(root, pattern.trim_start_matches('/'))) {
        let file = files::join(root, &path);
        let Ok(metadata) = std::fs::metadata(&file) else { continue };
        if metadata.is_dir() || metadata.modified().is_ok_and(|written| written < since) {
            continue;
        }
        let content = std::fs::read(&file).map_err(|e| e.to_string())?;
        junit::read(&content, &mut report).map_err(|e| format!("JUnit の XML を読めません（{}）: {e}", shown(root, &path)))?;
        read.push(path);
    }
    Ok((report, read))
}

/// パターンに当てはまる XML をすべて、書かれた時刻と一緒に読む。古い結果かは、呼び出し元が時刻で決める。
pub fn read_all(root: &Path, patterns: &[String]) -> Result<Vec<(TestReport, SystemTime)>, String> {
    let mut reports = vec![];
    for path in patterns.iter().flat_map(|pattern| files::glob(root, pattern.trim_start_matches('/'))) {
        let file = files::join(root, &path);
        let unreadable = |e: String| format!("JUnit の XML を読めません（{}）: {e}", shown(root, &path));
        let metadata = std::fs::metadata(&file).map_err(|e| unreadable(e.to_string()))?;
        if metadata.is_dir() {
            continue;
        }
        let written = metadata.modified().map_err(|e| unreadable(e.to_string()))?;
        let mut report = TestReport::default();
        junit::read(&std::fs::read(&file).map_err(|e| unreadable(e.to_string()))?, &mut report).map_err(unreadable)?;
        reports.push((report, written));
    }
    Ok(reports)
}

/// メッセージに書くパス。ルートが今のフォルダーなら、相対パスのまま書く。
fn shown(root: &Path, path: &str) -> String {
    match root.to_string_lossy().as_ref() {
        "" | "." => path.to_string(),
        root => format!("{}/{path}", root.trim_end_matches('/')),
    }
}

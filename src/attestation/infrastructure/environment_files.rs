//! 環境の記録のファイル（.sdh/env/<環境の名前>.json）。

use std::io::ErrorKind;
use std::path::Path;

use crate::attestation::domain::environment_json;
use crate::attestation::domain::environment_record::{EnvironmentRecord, path_of};
use crate::foundation::infrastructure::files;

/// 保存し、案件のルートからの相対パスを返す。書いている途中で止まっても、前の記録が壊れないようにする。
pub fn save(root: &Path, record: &EnvironmentRecord) -> Result<String, String> {
    let path = path_of(&record.environment);
    let written = files::replace(&files::join(root, &path), "part", environment_json::write(record));
    written.map_err(|e| format!("環境の記録 {path} を書けません：{e}"))?;
    Ok(path)
}

/// 環境の記録を読む。ファイルが無ければ None、読めなければその理由。
pub fn load(root: &Path, environment: &str) -> Result<Option<EnvironmentRecord>, String> {
    match std::fs::read(files::join(root, &path_of(environment))) {
        Ok(content) => {
            let text = String::from_utf8(content).map_err(|_| "UTF-8 ではありません".to_string())?;
            environment_json::read(&text, environment).map(Some)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

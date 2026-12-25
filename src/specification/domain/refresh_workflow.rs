//! 外部の仕様書のコピーを更新するワークフロー（GitHub Actions）の有無。

use super::project_files::ProjectFiles;

const WORKFLOWS_DIR: &str = ".github/workflows";
/// コピーの一覧を出すコマンド。ワークフローは、この一覧の取得元からコピーを更新する。
const LIST_COMMAND: &str = "sdh external list";

/// コピーを更新するワークフローのパス。名前の順で最初のもの。無ければ None。
/// `sdh external list` を、コメントでない行で呼ぶものを、更新するワークフローとみなす。
pub fn refresh_workflow(files: &dyn ProjectFiles) -> Option<String> {
    let mut paths = files.matching(&format!("{WORKFLOWS_DIR}/*"));
    paths.retain(|path| path.ends_with(".yml") || path.ends_with(".yaml"));
    paths.sort();
    paths.into_iter().find(|path| {
        let text = files.read(path).ok().and_then(|content| String::from_utf8(content).ok());
        text.is_some_and(|text| text.lines().any(|line| !line.trim_start().starts_with('#') && line.contains(LIST_COMMAND)))
    })
}

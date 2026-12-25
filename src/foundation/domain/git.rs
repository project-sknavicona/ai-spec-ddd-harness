//! git の出力の扱い。git の実行は `infrastructure::git` にある。

/// 引数を受け取って git を実行し、標準出力か誤りの文を返す関数。
/// 実際に実行するものは `infrastructure::git::runner` で作る。テストでは、応答を決めた関数を渡せる。
pub type GitCommand<'a> = dyn Fn(&[&str]) -> Result<String, String> + 'a;

/// リポジトリの最上位から見た、案件のフォルダーの場所（`proj/` の形。最上位なら空）。
/// git log・diff・status が返すパスは最上位からなので、[`under`] で案件からのパスに直す。
pub fn prefix(git: &GitCommand) -> String {
    git(&["rev-parse", "--show-prefix"]).unwrap_or_default().trim_end_matches(['\n', '\r']).to_string()
}

/// 最上位からのパスを、[`prefix`] のフォルダーからのパスにする。フォルダーの外なら None。
pub fn under<'a>(prefix: &str, path: &'a str) -> Option<&'a str> {
    path.strip_prefix(prefix)
}

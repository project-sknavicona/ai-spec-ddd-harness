//! テストや静的解析のツールが書いたパスを、案件のルートからの相対パスに直す。

/// パスを直すのに使う、案件の場所。値だけを持ち、フォルダーは読まない。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectPaths {
    /// 案件のルートの書き方。渡されたままのものと、絶対パスにしたもの
    pub roots: Vec<String>,
    /// go.mod の module。無ければ空
    pub go_module: String,
}

impl ProjectPaths {
    /// ルートからの `/` 区切りの相対パス。`file://`・絶対パス・先頭の `./` を除く。
    pub fn relative(&self, path: &str) -> String {
        let path = path.strip_prefix("file://").unwrap_or(path).replace('\\', "/");
        let below = |root: &String| {
            let root = root.replace('\\', "/");
            path.strip_prefix(&format!("{}/", root.trim_end_matches('/'))).map(str::to_string)
        };
        self.roots.iter().find_map(below).unwrap_or_else(|| path.trim_start_matches("./").to_string())
    }

    /// Go のツールが書いたパスを直す。パッケージのパスで書いてあれば、module の部分を除く。
    pub fn relative_go(&self, path: &str) -> String {
        let plain = path.strip_prefix("file://").unwrap_or(path).replace('\\', "/");
        match plain.strip_prefix(&format!("{}/", self.go_module)) {
            Some(rest) if !self.go_module.is_empty() => rest.to_string(),
            _ => self.relative(path),
        }
    }
}

/// go.mod の内容から module を読む。無ければ空。
/// foundation の go_mod::module_path より読める形が少ないが、受領証の出力を 0.9.19 と同じに保つため、置き換えない。
pub fn go_module(go_mod: &str) -> String {
    go_mod.lines().find_map(|line| line.strip_prefix("module ")).unwrap_or_default().trim().to_string()
}

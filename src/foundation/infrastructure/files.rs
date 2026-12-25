//! ファイルの検索と書き込み。相対パスは、どの OS でも `/` で区切る。

use std::path::{Path, PathBuf};

use crate::foundation::domain::path::match_glob;

/// `/` 区切りの相対パスを、root の下のパスにする。
pub fn join(root: &Path, rel: &str) -> PathBuf {
    let mut p = root.to_path_buf();
    p.extend(rel.split('/').filter(|part| !part.is_empty()));
    p
}

/// root の下のパスを、`/` 区切りの相対パスにする。root の外なら None。
pub fn relative(root: &Path, p: &Path) -> Option<String> {
    let parts: Vec<_> = p.strip_prefix(root).ok()?.components().map(|c| c.as_os_str().to_string_lossy()).collect();
    Some(parts.join("/"))
}

/// root の下で、パターン（`spec/*/model.yaml` の形）に当てはまるファイルとフォルダーを、相対パスの順に返す。
/// パターンの書き方は [`match_glob`] と同じ。`**` は使えない。
pub fn glob(root: &Path, pattern: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    let mut parts = pattern.split('/').peekable();
    while let Some(part) = parts.next() {
        let last = parts.peek().is_none();
        found = found.iter().flat_map(|dir| children(root, dir, part, last)).collect();
    }
    found.sort();
    found
}

/// フォルダー dir の中で、名前が part に当てはまるもの。パターンの途中（last が偽）では、フォルダーだけを返す。
fn children(root: &Path, dir: &str, part: &str, last: bool) -> Vec<String> {
    let is_pattern = part.contains(['*', '?', '[', '\\']);
    let names = if is_pattern {
        entries(&root.join(dir)).into_iter().map(|(name, _)| name).filter(|name| match_glob(part, name)).collect()
    } else {
        vec![part.to_string()]
    };
    names
        .into_iter()
        .map(|name| child(dir, &name))
        .filter(|rel| {
            let p = root.join(rel);
            if last { is_pattern || p.exists() } else { p.is_dir() }
        })
        .collect()
}

/// root の下のすべてのファイルを、フォルダーごとに名前の順に返す（フォルダー自体は含まない）。
/// skip_dir が真を返したフォルダー（相対パスで渡す）には入らない。
pub fn walk(root: &Path, skip_dir: &dyn Fn(&str) -> bool) -> Vec<String> {
    fn visit(root: &Path, dir: &str, skip_dir: &dyn Fn(&str) -> bool, out: &mut Vec<String>) {
        for (name, is_dir) in entries(&join(root, dir)) {
            let rel = child(dir, &name);
            if !is_dir {
                out.push(rel);
            } else if !skip_dir(&rel) {
                visit(root, &rel, skip_dir, out);
            }
        }
    }
    let mut out = vec![];
    visit(root, "", skip_dir, &mut out);
    out
}

fn child(dir: &str, name: &str) -> String {
    if dir.is_empty() { name.to_string() } else { format!("{dir}/{name}") }
}

/// フォルダーの中の名前と、フォルダーかどうか。名前の順。読めないフォルダーと、UTF-8 でない名前は飛ばす。
/// シンボリックリンクは、フォルダーを指していてもフォルダーとみなさない（循環を避けるため）。
fn entries(dir: &Path) -> Vec<(String, bool)> {
    let Ok(read) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<(String, bool)> =
        read.flatten().filter_map(|e| Some((e.file_name().into_string().ok()?, e.file_type().ok()?.is_dir()))).collect();
    out.sort();
    out
}

/// ファイルを書く。親のフォルダーが無ければ作る。
pub fn write(path: &Path, content: impl AsRef<[u8]>) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, content)
}

/// ファイルが無いときだけ書く。親のフォルダーは、いつも作る。書いたら真を返す。
pub fn write_if_missing(path: &Path, content: impl AsRef<[u8]>) -> std::io::Result<bool> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if path.exists() {
        return Ok(false);
    }
    std::fs::write(path, content).map(|()| true)
}

/// 隣に書いてから名前を変えて置く。途中で失敗しても、作りかけのファイルを path に残さない。
/// part_extension は、書いている間のファイルの拡張子（`mp3.part` など）。
pub fn replace(path: &Path, part_extension: &str, content: impl AsRef<[u8]>) -> std::io::Result<()> {
    let part = path.with_extension(part_extension);
    write(&part, content).and_then(|()| std::fs::rename(&part, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

#[cfg(test)]
mod tests {
    use super::super::temp_dir::TempDir;
    use super::*;

    fn folder(files: &[&str]) -> TempDir {
        let d = TempDir::new("sdh-files-").unwrap();
        for f in files {
            write(&join(d.path(), f), f).unwrap();
        }
        d
    }

    #[test]
    fn glob_returns_sorted_relative_paths() {
        let d = folder(&["spec/b/model.yaml", "spec/a/model.yaml", "spec/a/x.md", "spec/model.yaml", "日本/あ.yaml"]);
        let g = |p: &str| glob(d.path(), p);
        assert_eq!(g("spec/*/model.yaml"), ["spec/a/model.yaml", "spec/b/model.yaml"]);
        assert_eq!(g("spec/*"), ["spec/a", "spec/b", "spec/model.yaml"]);
        assert_eq!(g("spec/a/x.md"), ["spec/a/x.md"]);
        assert_eq!(g("*/あ.yaml"), ["日本/あ.yaml"]);
        assert!(g("spec/none.yaml").is_empty() && g("spec/*/none.yaml").is_empty() && g("none/*").is_empty());
    }

    #[test]
    fn walk_skips_folders() {
        let d = folder(&["b.txt", "a/z.txt", "a/b/c.txt", "target/x"]);
        assert_eq!(walk(d.path(), &|p| p == "target"), ["a/b/c.txt", "a/z.txt", "b.txt"]);
        assert!(walk(&d.path().join("none"), &|_| false).is_empty());
        assert_eq!(relative(d.path(), &join(d.path(), "a//b/c.txt")), Some("a/b/c.txt".into()));
        assert_eq!(relative(d.path(), Path::new("/none")), None);
    }

    #[test]
    fn write_if_missing_keeps_what_is_there() {
        let d = folder(&["a"]);
        assert!(!write_if_missing(&d.path().join("a"), "new").unwrap());
        assert!(write_if_missing(&d.path().join("x/b"), "new").unwrap());
        assert_eq!(std::fs::read_to_string(d.path().join("a")).unwrap(), "a");
    }

    #[test]
    fn replace_leaves_no_part_file() {
        let d = folder(&["a.mp3", "dir.mp3/x"]);
        replace(&d.path().join("a.mp3"), "mp3.part", "new").unwrap();
        assert_eq!(std::fs::read_to_string(d.path().join("a.mp3")).unwrap(), "new");
        assert!(replace(&d.path().join("dir.mp3"), "mp3.part", "new").is_err());
        assert_eq!(walk(d.path(), &|_| false), ["a.mp3", "dir.mp3/x"]);
    }
}

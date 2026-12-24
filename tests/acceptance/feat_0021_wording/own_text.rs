//! sdh 自身の文に、使わないと決めた比喩が無いこと。

use std::path::Path;

use sdh::foundation::infrastructure::files::{join, walk};

use super::super::support::{Workspace, repo_root};

/// この語だけは、並べて書かないと調べられない。このファイルは tests/ にあるので、調べる対象に入らない。
const METAPHORS: [&str; 11] = ["溶け", "揺れ", "揺ら", "ピンぼけ", "北極星", "望遠鏡", "視野", "物差し", "土台", "指紋", "楽な道"];
const PLACES: [&str; 5] = ["docs", "skills", "agents", "templates", "src"];
/// 言い換えの辞書と、それを説明する文書。辞書のテストには、比喩を書いていない。
const EXCLUDED: [&str; 2] = ["src/showcase/domain/wording.yaml", "docs/07-wording.md"];

/// 比喩を「ファイル:行 語」の形で返す。
fn metaphors(root: &Path) -> Vec<String> {
    let mut paths = vec!["README.md".to_string()];
    for place in PLACES {
        paths.extend(walk(&join(root, place), &|_| false).into_iter().map(|path| format!("{place}/{path}")));
    }
    paths.retain(|path| !EXCLUDED.contains(&path.as_str()));
    let mut found = vec![];
    for path in paths {
        let Ok(text) = std::fs::read_to_string(join(root, &path)) else { continue };
        for (index, line) in text.lines().enumerate().filter(|(_, line)| !line.starts_with("- 比喩は使わず、")) {
            found.extend(METAPHORS.iter().filter(|word| line.contains(*word)).map(|word| format!("{path}:{} {word}", index + 1)));
        }
    }
    found
}

#[test]
fn ac_0021_13_metaphor() {
    let found = metaphors(repo_root());
    println!("実際: sdh の文にある比喩={found:?}");
    assert!(PLACES.iter().all(|place| !walk(&join(repo_root(), place), &|_| false).is_empty()), "調べる場所が空");
    assert!(found.is_empty());

    let w = Workspace::empty();
    w.write("README.md", "- 比喩は使わず、土台とは書かない\n").write("docs/a.md", "説明\n");
    assert!(metaphors(w.path()).is_empty());
    w.write("docs/a.md", "説明\n設計の土台\n");
    let found = metaphors(w.path());
    println!("実際: 1 語を足したとき={found:?}");
    assert_eq!(found, ["docs/a.md:2 土台"]);
}

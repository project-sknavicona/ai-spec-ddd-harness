//! 台本の読み込み。from のスライドを、指したストーリーのデモのスライドに置き換え、台本のハッシュ値を求める。

use std::collections::BTreeMap;

use super::demo_place::story_script;
use super::demo_script::{DemoScript, Scene, SceneRef};
use crate::foundation::domain::digest::sha256_hex;
use crate::foundation::domain::yaml_decode::from_str;
use crate::specification::domain::project_files::ProjectFiles;

/// 読み込んだ台本。
#[derive(Debug, Clone)]
pub struct LoadedScript {
    pub path: String,
    /// from のスライドは、指した先の内容になっている
    pub script: DemoScript,
    /// 台本のファイルの内容
    pub content: Vec<u8>,
    /// 台本と、from で指した台本の内容のハッシュ値（16 進 16 桁）。HTML に埋め込む（INV-0801-MATCH-HTML）
    pub digest: String,
}

/// 台本を読む。誤りは、台本のパスで始まる文で返す。形の検査はしない。
pub fn load_script(files: &dyn ProjectFiles, path: &str) -> Result<LoadedScript, String> {
    let content = files.read(path).map_err(|e| format!("{path} を読めません: {e}"))?;
    let mut script = parse(path, &content)?;
    let mut stories = StoryDemos { files, contents: BTreeMap::new() };
    let is_product = script.kind.is_empty() || script.kind().is_product();
    let mut errors = vec![];
    for (at, scene) in script.scenes.iter_mut().enumerate() {
        let Some(from) = scene.from.clone() else { continue };
        let used = if is_product { stories.scene(&from, scene) } else { Err("from は製品のデモにだけ書きます".into()) };
        match used {
            Ok(used) => *scene = used,
            Err(reason) => errors.push(format!("スライド {}：{reason}", at + 1)),
        }
    }
    if !errors.is_empty() {
        return Err(format!("{path}：{}", errors.join("／")));
    }
    let digest = digest(&content, &stories.contents);
    Ok(LoadedScript { path: path.to_string(), script, content, digest })
}

/// 台本の YAML を読む。
pub fn parse(path: &str, content: &[u8]) -> Result<DemoScript, String> {
    from_str(&String::from_utf8_lossy(content)).map_err(|e| format!("{path} を読めません: {e}"))
}

/// HTML に埋め込まれた、台本のハッシュ値。
pub fn embedded_digest(html: &str) -> Option<&str> {
    let (_, rest) = html.split_once("<meta name=\"sdh-demo-digest\" content=\"")?;
    rest.split_once('"').map(|(digest, _)| digest)
}

/// 台本の後に、from が指す台本を、パスの順に 1 回ずつつないで計算する。つなぎ方を変えると、前に作った HTML がすべて古くなる。
fn digest(content: &[u8], stories: &BTreeMap<String, Vec<u8>>) -> String {
    let mut all = content.to_vec();
    for (path, content) in stories {
        all.extend_from_slice(format!("\n--- {path}\n").as_bytes());
        all.extend_from_slice(content);
    }
    sha256_hex(&all)[..16].to_string()
}

/// from が指すストーリーのデモ。読んだ内容を、ハッシュ値の計算のために残す。
struct StoryDemos<'a> {
    files: &'a dyn ProjectFiles,
    contents: BTreeMap<String, Vec<u8>>,
}

impl StoryDemos<'_> {
    /// from が指すスライド。story と mood だけは、製品の台本に書いたものを優先する。
    fn scene(&mut self, from: &SceneRef, written: &Scene) -> Result<Scene, String> {
        let only_from = Scene { story: written.story.clone(), mood: written.mood.clone(), from: written.from.clone(), ..Default::default() };
        if *written != only_from {
            return Err(
                "from と一緒に、title・lines・screen などは書きません（指したスライドをそのまま使う。気分だけは mood で変えられる）".into()
            );
        }
        let path = story_script(&from.story);
        if !self.contents.contains_key(&path) {
            let content = self.files.read(&path).map_err(|_| format!("from のストーリーのデモ {path} がありません"))?;
            self.contents.insert(path.clone(), content);
        }
        let demo = parse(&path, &self.contents[&path])?;
        let index = usize::try_from(from.scene).ok().and_then(|n| n.checked_sub(1));
        let scene = index.and_then(|i| demo.scenes.get(i)).ok_or_else(|| {
            format!("{path} にスライド {} はありません（スライドは 1〜{}）", from.scene, demo.scenes.len())
        })?;
        let written_or = |written: &str, default: &str| if written.is_empty() { default.to_string() } else { written.to_string() };
        Ok(Scene {
            story: written_or(&written.story, &from.story),
            mood: written_or(&written.mood, &scene.mood),
            from: Some(from.clone()),
            ..scene.clone()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specification::domain::project_files::FilesInMemory;

    const STORY: &str = "kind: story\nscenes:\n  - { title: 一, narration: 最初, mood: worried }\n  - { title: 二, narration: 次, story: X }\n";

    fn load(product: &str) -> Result<LoadedScript, String> {
        load_script(&FilesInMemory::new([("demo/product.yaml", product), ("demo/story-S.yaml", STORY)]), "demo/product.yaml")
    }

    #[test]
    fn scene_is_taken_from_the_story_demo() {
        let loaded = load("kind: product\nscenes:\n  - from: { story: S, scene: 1 }\n  - { from: { story: S, scene: 2 }, mood: bright }\n").unwrap();
        let shown: Vec<_> = loaded.script.scenes.iter().map(|s| (s.title.as_str(), s.story.as_str(), s.mood.as_str())).collect();
        assert_eq!(shown, [("一", "S", "worried"), ("二", "S", "bright")]);
        // 同じ台本は 1 回だけつなぐ
        let source = [&loaded.content[..], b"\n--- demo/story-S.yaml\n", STORY.as_bytes()].concat();
        assert_eq!(loaded.digest, sha256_hex(&source)[..16]);
    }

    #[test]
    fn every_wrong_reference_is_reported() {
        let e = load("scenes:\n  - from: { story: S, scene: 0 }\n  - from: { story: T, scene: 1 }\n  - { from: { story: S, scene: 1 }, seconds: 1 }\n").unwrap_err();
        assert!(e.starts_with("demo/product.yaml：スライド 1：demo/story-S.yaml にスライド 0 はありません（スライドは 1〜2）／スライド 2：from の"), "{e}");
        assert!(e.contains("／スライド 3：from と一緒に"), "{e}");
        assert!(load("kind: change\nscenes: [{ from: { story: S, scene: 1 } }]\n").unwrap_err().ends_with("from は製品のデモにだけ書きます"));
        assert!(load("scenes: 3\n").unwrap_err().starts_with("demo/product.yaml を読めません: line 1"));
    }

    #[test]
    fn digest_in_html() {
        assert_eq!(embedded_digest("<x><meta name=\"sdh-demo-digest\" content=\"ab\"><b c=\"\">"), Some("ab"));
        assert_eq!(embedded_digest("<meta name=\"sdh-demo-digest\" content=\"ab"), None);
        assert_eq!(embedded_digest(""), None);
    }
}

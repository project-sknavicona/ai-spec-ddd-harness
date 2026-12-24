//! ストーリーのデモの初期版（INV-0803-KEEP-INITIAL）。初めて書き直すときに、最後のコミットの台本から作る。

use super::demo_form::image_path;
use super::demo_place::initial_script;
use super::demo_script::{DemoKind, DemoScript, INITIAL_EDITION, Scene};

/// 初期版の画像のフォルダー（台本のフォルダーから）。
const IMAGES_DIR: &str = "assets/initial";

/// 初期版の画像 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitialImage {
    /// 台本に書かれた src
    src: String,
    /// 初期版の台本に書く src
    initial_src: String,
    /// もとの画像のパス（案件のルートから）
    pub original: String,
    /// 初期版の画像のパス（案件のルートから）。最新の版が同じ名前の画像を書き換えても、初期版の見た目は変わらない
    pub copy: String,
}

/// 最後のコミットの台本から作る初期版。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitialEdition {
    /// もとの台本のパス
    script_path: String,
    committed: String,
    has_date: bool,
    /// コピーする画像。src の順
    pub images: Vec<InitialImage>,
}

impl InitialEdition {
    /// 初期版の台本のパス。
    pub fn path(story: &str) -> String {
        initial_script(story)
    }

    /// committed は最後のコミットの台本の内容、script はそれを読んだもの。
    /// 別のストーリーの台本か、ストーリーのデモでなければ、初期版にしないので None。
    pub fn of(script_path: &str, committed: String, script: &DemoScript, story: &str) -> Option<InitialEdition> {
        if !matches!(script.kind(), DemoKind::Story | DemoKind::InitialStory) || script.story != story {
            return None;
        }
        let mut sources: Vec<&str> =
            script.scenes.iter().flat_map(Scene::screens).filter(|screen| screen.kind == "image").map(|screen| screen.src.as_str()).collect();
        sources.sort();
        sources.dedup();
        let image = |src: &str| {
            let initial_src = format!("{IMAGES_DIR}/{story}/{}", src.strip_prefix("assets/").unwrap_or(src));
            let (original, copy) = (image_path(script_path, src), image_path(script_path, &initial_src));
            InitialImage { src: src.to_string(), initial_src, original, copy }
        };
        Some(InitialEdition {
            script_path: script_path.to_string(),
            has_date: !script.date.is_empty(),
            images: sources.into_iter().map(image).collect(),
            committed,
        })
    }

    /// 初期版の台本の内容。first_commit_date は、もとの台本を初めてコミットした日。台本に date があれば使わない。
    pub fn content(&self, first_commit_date: Option<&str>) -> String {
        let date = first_commit_date.filter(|_| !self.has_date).map(|date| format!("date: {date}\n")).unwrap_or_default();
        let mut body = self.committed.clone();
        for image in &self.images {
            body = replace_src(&body, &image.src, &image.initial_src);
        }
        let comment = format!("# sdh demo が残したストーリーのデモの初期版（{} の最初の版）。書き直しません", self.script_path);
        format!("{comment}\nedition: {INITIAL_EDITION}\n{date}{body}")
    }
}

/// `src:` の値が from と同じ所だけを、to に置き換える。引用符はそのまま残し、ほかの所は変えない。
fn replace_src(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("src:") {
        let after_key = &rest[at + "src:".len()..];
        let value = after_key.trim_start_matches([' ', '\t']);
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
        let value = quote.map_or(value, |_| &value[1..]);
        out.push_str(&rest[..rest.len() - value.len()]);
        rest = value;
        let ends = |after: &str| match quote {
            Some(quote) => after.starts_with(quote),
            None => after.is_empty() || after.starts_with([',', '}', ' ', '\n', '\r', '\t', ']']),
        };
        if let Some(after) = value.strip_prefix(from).filter(|after| ends(after)) {
            out.push_str(to);
            rest = after;
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_src_values_are_replaced() {
        let text = "a: x.png\nb: { src: x.png, c: 1 }\nsrc:\t\"x.png\"\nsrc: 'x.png'\nsrc: x.png.bak\nsrc: \"x.png\nsrc: x.png";
        let want = "a: x.png\nb: { src: y, c: 1 }\nsrc:\t\"y\"\nsrc: 'y'\nsrc: x.png.bak\nsrc: \"x.png\nsrc: y";
        assert_eq!(replace_src(text, "x.png", "y"), want);
    }

    #[test]
    fn other_scripts_are_not_kept() {
        let script = |kind: &str, story: &str| DemoScript { kind: kind.into(), story: story.into(), ..Default::default() };
        let of = |script: DemoScript| InitialEdition::of("demo/story-A.yaml", String::new(), &script, "A");
        assert!(of(script("story", "A")).is_some());
        assert!(of(script("story", "B")).is_none() && of(script("product", "A")).is_none());
    }
}

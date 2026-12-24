//! デモのファイルの保存先。パスは、案件のルートからの `/` 区切りの相対パス。

use super::demo_script::{DemoKind, DemoScript};
use super::speech::Speech;
use crate::foundation::domain::path::base;
use crate::specification::domain::record_place::DEMO_DIR;

/// 台本を探すパターン。
pub const SCRIPT_PATTERN: &str = "demo/*.yaml";
/// 製品のデモの台本。
pub const PRODUCT_SCRIPT: &str = "demo/product.yaml";
/// 製品のデモの台本の、以前の保存先。
pub const OLD_PRODUCT_SCRIPT: &str = "demo/full.yaml";
/// git から除外するファイルの一覧。
pub const IGNORE_FILE: &str = "demo/.gitignore";
/// [`IGNORE_FILE`] の内容。音声だけを除外する（INV-0804-NO-AUDIO-IN-GIT）。
pub const IGNORE_CONTENT: &str = "# sdh が置く。台本（*.yaml）と HTML はコミットし、ローカルで作る音声は除外する\naudio/\n";

/// ストーリーのデモの台本。
pub fn story_script(story: &str) -> String {
    format!("{DEMO_DIR}/story-{story}.yaml")
}

/// ストーリーのデモの、初期版の台本。
pub fn initial_script(story: &str) -> String {
    format!("{DEMO_DIR}/story-{story}-initial.yaml")
}

/// 変更点のデモの台本。
pub fn change_script(change: &str) -> String {
    format!("{DEMO_DIR}/change-{change}.yaml")
}

/// 台本から作る HTML。
pub fn html_of(script_path: &str) -> String {
    format!("{}.html", script_path.strip_suffix(".yaml").unwrap_or(script_path))
}

/// 台本の音声のフォルダー。
pub fn audio_dir(script_path: &str) -> String {
    format!("{DEMO_DIR}/{}", audio_dir_from_html(script_path))
}

/// 音声のファイル。
pub fn audio_file(script_path: &str, speech: &Speech) -> String {
    format!("{DEMO_DIR}/{}", audio_link(script_path, speech))
}

/// HTML に書く、音声への相対パス。
pub fn audio_link(script_path: &str, speech: &Speech) -> String {
    format!("{}/{}.mp3", audio_dir_from_html(script_path), speech.file_stem())
}

/// どのデモの音声かを問わず、同じ名前の音声を探すパターン。
pub fn same_audio_pattern(audio_file: &str) -> String {
    format!("{DEMO_DIR}/audio/*/{}", base(audio_file))
}

fn audio_dir_from_html(script_path: &str) -> String {
    format!("audio/{}", base(script_path).trim_end_matches(".yaml"))
}

/// 種類で決まる台本の保存先。ID が無いか、種類が分からなければ None。
pub fn expected_script(script: &DemoScript) -> Option<String> {
    let with_id = |id: &str, place: fn(&str) -> String| (!id.is_empty()).then(|| place(id));
    match script.kind() {
        DemoKind::Product => Some(PRODUCT_SCRIPT.into()),
        DemoKind::OldProduct => Some(OLD_PRODUCT_SCRIPT.into()),
        DemoKind::Story => with_id(&script.story, story_script),
        DemoKind::InitialStory => with_id(&script.story, initial_script),
        DemoKind::Change => with_id(&script.change, change_script),
        DemoKind::Unknown => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_places() {
        let speech = Speech { speaker: "2".into(), speed: 1.0, say: "a".into() };
        let name = speech.file_stem();
        assert_eq!(audio_file("demo/full.yaml", &speech), format!("demo/audio/full/{name}.mp3"));
        assert_eq!(audio_link("demo/full.yaml", &speech), format!("audio/full/{name}.mp3"));
        assert_eq!(same_audio_pattern(&audio_file("demo/full.yaml", &speech)), format!("demo/audio/*/{name}.mp3"));
        assert_eq!((audio_dir("demo/full.yaml").as_str(), html_of("demo/full.yaml").as_str()), ("demo/audio/full", "demo/full.html"));
    }
}

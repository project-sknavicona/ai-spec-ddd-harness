//! 集約 DemoScript：デモの台本（demo/*.yaml）の項目。
//! 形の検査は [`demo_form`](super::demo_form)、ページの組み立ては [`demo_slides`](super::demo_slides) にある。

use super::demo_line::{Line, split_lines};
use super::speech::Speech;
use crate::yaml_fields;

/// 台本の format の値。
pub const DEMO_FORMAT: &str = "sdh/demo@1";
/// 初期版の台本の edition の値。
pub const INITIAL_EDITION: &str = "initial";

/// 利用規約を確認した声のクレジット（NOTICE.md）。これ以外の声は受け付けない（INV-0802-CREDIT）。
pub const CONFIRMED_CREDITS: [&str; 3] = ["VOICEVOX:冥鳴ひまり", "VOICEVOX:ずんだもん", "VOICEVOX:四国めたん"];
const DEFAULT_SPEAKER: &str = "2";
const DEFAULT_CREDIT: &str = "VOICEVOX:四国めたん";

/// 台本の全体。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DemoScript {
    pub format: String,
    /// 種類。意味は [`DemoScript::kind`] で読む
    pub kind: String,
    /// 変更要求の ID（変更点のデモ）
    pub change: String,
    /// ストーリーの ID（ストーリーのデモでは必須）
    pub story: String,
    /// 初期版なら `initial`
    pub edition: String,
    /// 変えた日か、最初に作った日（YYYY-MM-DD）
    pub date: String,
    pub title: String,
    /// 表紙に出す要約
    pub summary: String,
    /// 表紙の読み。空なら、題と要約を読む
    pub say: String,
    pub mood: String,
    /// 製品の紹介文。資料の最初のページに出す
    pub about: String,
    pub voice: Option<DemoVoice>,
    /// 用語の読み。say の無いすべてのセリフに適用する
    pub readings: Vec<Reading>,
    pub chapters: Vec<Chapter>,
    pub scenes: Vec<Scene>,
}

// 誤りの文に出る名前は、0.9.19 と同じにする
yaml_fields!(DemoScript as "Demo" {
    format: "format", kind: "kind", change: "change", story: "story", edition: "edition", date: "date", title: "title",
    summary: "summary", say: "say", mood: "mood", about: "about", voice: "voice", readings: "readings",
    chapters: "chapters", scenes: "scenes",
});

/// 台本の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoKind {
    /// 製品の全体（product）
    Product,
    /// 製品の全体の、以前の書き方（full）
    OldProduct,
    /// ストーリー 1 つ（story）
    Story,
    /// ストーリー 1 つの、最初に作ったときの版（story で edition が initial）
    InitialStory,
    /// 変更要求の変更点（change）
    Change,
    /// 種類が書かれていないか、決めた値でない
    Unknown,
}

impl DemoKind {
    /// 製品のデモか（以前の書き方を含む）。
    pub fn is_product(self) -> bool {
        matches!(self, DemoKind::Product | DemoKind::OldProduct)
    }

    /// 画面に出す名前。
    pub fn label(self) -> &'static str {
        match self {
            DemoKind::Change => "後から変えたことの紹介",
            DemoKind::InitialStory => "要望ごとの紹介（最初に作ったときの版）",
            DemoKind::Story => "要望ごとの紹介",
            DemoKind::Product | DemoKind::OldProduct | DemoKind::Unknown => "全体の紹介",
        }
    }
}

impl DemoScript {
    pub fn kind(&self) -> DemoKind {
        match self.kind.as_str() {
            "product" => DemoKind::Product,
            "full" => DemoKind::OldProduct,
            "story" if self.edition == INITIAL_EDITION => DemoKind::InitialStory,
            "story" => DemoKind::Story,
            "change" => DemoKind::Change,
            _ => DemoKind::Unknown,
        }
    }

    /// 使う声。話者もクレジットも書いていなければ、四国めたん。速さが 0 以下なら 1.0。
    pub fn effective_voice(&self) -> DemoVoice {
        let mut voice = self.voice.clone().unwrap_or_default();
        if voice.speaker.is_empty() && voice.credit.is_empty() {
            voice.speaker = DEFAULT_SPEAKER.into();
            voice.credit = DEFAULT_CREDIT.into();
        }
        if voice.speed <= 0.0 {
            voice.speed = 1.0;
        }
        voice
    }
}

/// 読み上げる声。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DemoVoice {
    /// VOICEVOX の話者（スタイル）の番号
    pub speaker: String,
    /// 声の利用規約が求める表示
    pub credit: String,
    pub speed: f64,
}

yaml_fields!(DemoVoice { speaker: "speaker", credit: "credit", speed: "speed" });

impl DemoVoice {
    /// この声で読む文。
    pub fn speech(&self, say: &str) -> Speech {
        Speech { speaker: self.speaker.clone(), speed: self.speed, say: say.to_string() }
    }
}

/// 用語の読み。字幕の word を、読み上げるときだけ say に替える。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    pub word: String,
    pub say: String,
}

yaml_fields!(Reading { word: "word", say: "say" });

/// 製品のデモの章。ストーリー 1 つに 1 つ書く。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chapter {
    pub story: String,
    pub title: String,
    /// 章の始めに話すこと（誰が、何に困っていたか）
    pub narration: String,
    pub say: String,
    pub mood: String,
}

yaml_fields!(Chapter { story: "story", title: "title", narration: "narration", say: "say", mood: "mood" });

/// スライド 1 枚。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub title: String,
    /// 説明するストーリー。製品のデモでは、同じストーリーのスライドが 1 つの章になる
    pub story: String,
    pub lines: Vec<Line>,
    /// lines の代わりに書く文。1 文ずつのセリフに分ける
    pub narration: String,
    pub say: String,
    /// 表示する長さ（秒）。セリフのほうが長ければ、セリフに合わせる
    pub seconds: i64,
    pub points: Vec<String>,
    /// 変更点のデモの「前」の画面
    pub before: Option<Screen>,
    pub screen: Option<Screen>,
    pub mood: String,
    /// ストーリーのデモのスライドをそのまま使うときの、指す先
    pub from: Option<SceneRef>,
}

yaml_fields!(Scene {
    title: "title", story: "story", lines: "lines", narration: "narration", say: "say", seconds: "seconds",
    points: "points", before: "before", screen: "screen", mood: "mood", from: "from",
});

impl Scene {
    /// 話すセリフ。lines が無ければ、narration を 1 文ずつに分ける。
    pub fn spoken(&self) -> Vec<Line> {
        if self.lines.is_empty() { split_lines(&self.narration, &self.say) } else { self.lines.clone() }
    }

    /// 前と後の画面のうち、書いてあるもの。
    pub fn screens(&self) -> impl Iterator<Item = &Screen> {
        self.screen.iter().chain(&self.before)
    }
}

/// ストーリーのデモのスライドを指す。scene は 1 から数える。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneRef {
    pub story: String,
    pub scene: i64,
}

yaml_fields!(SceneRef { story: "story", scene: "scene" });

/// スライドに出す画面。kind は html・terminal・image。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Screen {
    pub kind: String,
    /// html の断片か、端末の入出力
    pub body: String,
    /// 画像のパス（台本のフォルダーから）
    pub src: String,
    pub caption: String,
}

yaml_fields!(Screen { kind: "kind", body: "body", src: "src", caption: "caption" });

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_and_label() {
        let kind = |kind: &str, edition: &str| DemoScript { kind: kind.into(), edition: edition.into(), ..Default::default() }.kind();
        assert_eq!(kind("story", "initial"), DemoKind::InitialStory);
        assert_eq!(kind("product", "initial"), DemoKind::Product);
        assert_eq!(kind("", ""), DemoKind::Unknown);
        assert_eq!(kind("full", "").label(), "全体の紹介");
        assert!(kind("full", "").is_product() && !kind("story", "").is_product());
    }

    #[test]
    fn default_voice_needs_both_blank() {
        let with = |speaker: &str, credit: &str, speed: f64| {
            let voice = DemoVoice { speaker: speaker.into(), credit: credit.into(), speed };
            DemoScript { voice: Some(voice), ..Default::default() }.effective_voice()
        };
        assert_eq!(DemoScript::default().effective_voice(), with("2", "VOICEVOX:四国めたん", 1.0));
        assert_eq!(with("", "VOICEVOX:ずんだもん", 1.2).speaker, "");
        assert_eq!(with("3", "", -1.0).speed, 1.0);
    }
}

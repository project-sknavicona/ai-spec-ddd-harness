//! 台本の形の検査。誤りは、見つけた順の文で返す。

use std::collections::BTreeSet;
use std::path::Path;

use super::demo_line::{Line, MAX_LINE_CHARS, split_lines};
use super::demo_place::{OLD_PRODUCT_SCRIPT, PRODUCT_SCRIPT, expected_script};
use super::demo_script::{CONFIRMED_CREDITS, Chapter, DEMO_FORMAT, DemoKind, DemoScript, INITIAL_EDITION, Scene, Screen};
use super::speech::{MOODS, is_mood};
use crate::specification::domain::project_files::ProjectFiles;
use crate::specification::domain::spec::Spec;

/// 台本の誤りをすべて返す。from のスライドは、指した先の内容に置き換えてあるものを渡す。
pub fn form_errors(script: &DemoScript, script_path: &str, spec: &Spec, files: &dyn ProjectFiles) -> Vec<String> {
    let mut check = FormCheck { script, script_path, spec, files, errors: vec![] };
    check.head();
    if script.kind().is_product() {
        check.chapters();
        check.chapter_order();
    }
    check.place();
    check.common_items();
    check.voice();
    for (at, scene) in script.scenes.iter().enumerate() {
        check.scene(&format!("スライド {}", at + 1), scene);
    }
    check.errors
}

struct FormCheck<'a> {
    script: &'a DemoScript,
    script_path: &'a str,
    spec: &'a Spec,
    files: &'a dyn ProjectFiles,
    errors: Vec<String>,
}

impl FormCheck<'_> {
    fn error(&mut self, message: impl Into<String>) {
        self.errors.push(message.into());
    }

    fn has_story(&self, id: &str) -> bool {
        self.spec.stories.iter().any(|story| story.value.id == id)
    }

    fn mood(&mut self, at: &str, mood: &str) {
        if !is_mood(mood) {
            self.error(format!("{at}mood は {} のどれかです", MOODS.join("・")));
        }
    }

    fn head(&mut self) {
        let script = self.script;
        if script.format != DEMO_FORMAT {
            self.error(format!("format は {DEMO_FORMAT} です"));
        }
        if !script.edition.is_empty() && script.kind() != DemoKind::InitialStory {
            self.error(format!("edition は、ストーリーのデモ（kind: story）の初期版にだけ {INITIAL_EDITION} と書きます"));
        }
        self.mood("表紙の ", &script.mood);
        if !script.chapters.is_empty() && !script.kind().is_product() {
            self.error("chapters（章）は、製品のデモにだけ書きます");
        }
    }

    fn chapters(&mut self) {
        for (at, chapter) in self.script.chapters.iter().enumerate() {
            self.chapter(&format!("章 {}", at + 1), chapter);
        }
    }

    fn chapter(&mut self, at: &str, chapter: &Chapter) {
        if !self.has_story(&chapter.story) {
            self.error(format!("{at}：ストーリー {} はありません", chapter.story));
        }
        if chapter.title.trim().is_empty() || chapter.narration.trim().is_empty() {
            self.error(format!("{at}：title（章の題）と narration（誰が、何に困っていたか）が要ります"));
        }
        for (n, line) in split_lines(&chapter.narration, &chapter.say).iter().enumerate() {
            self.line(&format!("{at} のセリフ {}", n + 1), line);
        }
        self.mood(&format!("{at}："), &chapter.mood);
        if !self.script.scenes.iter().any(|scene| scene.story == chapter.story) {
            self.error(format!("{at}：ストーリー {} のスライドがありません（スライドの story に書く）", chapter.story));
        }
    }

    /// 同じストーリーのスライドが続いていて、そのストーリーの章があるか。
    fn chapter_order(&mut self) {
        let mut seen = BTreeSet::new();
        let mut previous = "";
        for (at, scene) in self.script.scenes.iter().enumerate() {
            let story = scene.story.as_str();
            let is_new = !story.is_empty() && story != previous;
            previous = story;
            if !is_new {
                continue;
            }
            if !seen.insert(story) {
                self.error(format!("スライド {}：ストーリー {story} のスライドは、章ごとにまとめて並べます（離れた所にもあります）", at + 1));
            }
            if !self.script.chapters.iter().any(|chapter| chapter.story == story) {
                self.error(format!("スライド {}：ストーリー {story} の章（chapters）がありません（章の題と、誰が何に困っていたかを書く）", at + 1));
            }
        }
    }

    /// 種類ごとに決めた場所にあるか。
    fn place(&mut self) {
        let (script, kind) = (self.script, self.script.kind());
        if kind == DemoKind::Change && !script.change.is_empty() && !self.spec.changes.iter().any(|c| c.value.id == script.change) {
            self.error(format!("変更要求 {} はありません", script.change));
        }
        let expected = expected_script(script);
        if expected.as_deref() == Some(self.script_path) {
            return;
        }
        let expected = expected.unwrap_or_default();
        self.error(match kind {
            DemoKind::Product => format!("製品のデモ（kind: product）の台本は {PRODUCT_SCRIPT} に置きます"),
            DemoKind::OldProduct => {
                format!("製品のデモの旧名（kind: full）の台本は {OLD_PRODUCT_SCRIPT} に置きます（新しく書くなら kind: product で {PRODUCT_SCRIPT}）")
            }
            DemoKind::Story | DemoKind::InitialStory if script.story.is_empty() => {
                "ストーリーのデモ（kind: story）には story（ストーリーの ID）が要ります".into()
            }
            DemoKind::Story | DemoKind::InitialStory => format!("{}の台本は {expected} に置きます", kind.label()),
            DemoKind::Change if script.change.is_empty() => "変更のデモ（kind: change）には change（変更要求の ID）が要ります".into(),
            DemoKind::Change => format!("変更のデモの台本は {expected} に置きます"),
            DemoKind::Unknown => "kind は product（製品）・story（ストーリー）・change（変更点だけ）のどれかです".into(),
        });
    }

    fn common_items(&mut self) {
        let script = self.script;
        if !script.story.is_empty() && !self.has_story(&script.story) {
            self.error(format!("ストーリー {} はありません", script.story));
        }
        if !script.date.is_empty() && !has_date_form(&script.date) {
            self.error(format!("date（{}）は、2026-12-22 の形で書きます", script.date));
        }
        if script.title.trim().is_empty() {
            self.error("title（デモの題）が要ります");
        }
        if script.scenes.is_empty() {
            self.error("scenes（スライド）が 1 つも無い");
        }
    }

    fn voice(&mut self) {
        let voice = self.script.effective_voice();
        if !is_digits(&voice.speaker) {
            self.error("voice の speaker（VOICEVOX の話者の番号）は数で書きます");
        }
        if !CONFIRMED_CREDITS.contains(&voice.credit.as_str()) {
            self.error(format!("voice の credit は、利用規約を確認した声のどれかです（{}。NOTICE.md）", CONFIRMED_CREDITS.join("・")));
        }
    }

    fn scene(&mut self, at: &str, scene: &Scene) {
        if scene.title.trim().is_empty() {
            self.error(format!("{at}：title が要ります"));
        }
        if !scene.story.is_empty() && !self.has_story(&scene.story) {
            self.error(format!("{at}：ストーリー {} はありません", scene.story));
        }
        self.mood(&format!("{at}："), &scene.mood);
        let lines = scene.spoken();
        if lines.is_empty() {
            self.error(format!("{at}：lines（セリフ）が要ります"));
        }
        if !scene.lines.is_empty() && !(scene.narration.trim().is_empty() && scene.say.trim().is_empty()) {
            self.error(format!("{at}：lines（セリフ）を書いたら、narration と say は書きません"));
        }
        for (n, line) in lines.iter().enumerate() {
            let at = format!("{at} のセリフ {}", n + 1);
            self.line(&at, line);
            for focus in line.focus.split_whitespace() {
                if let Err(reason) = check_focus(focus, scene.screen.as_ref()) {
                    self.error(format!("{at}：focus {focus:?} ：{reason}"));
                }
            }
        }
        if scene.seconds < 0 {
            self.error(format!("{at}：seconds は 0 以上です"));
        }
        for (name, screen) in [("screen", &scene.screen), ("before", &scene.before)] {
            if let Some(screen) = screen {
                self.screen(&format!("{at}：{name} "), screen);
            }
        }
    }

    /// セリフの字幕があり、長すぎないか。初期版は書き直さないので、長さを見ない。
    fn line(&mut self, at: &str, line: &Line) {
        if line.text.trim().is_empty() {
            self.error(format!("{at}：text（字幕）が要ります"));
        }
        let chars = line.text.chars().count();
        if chars > MAX_LINE_CHARS && self.script.kind() != DemoKind::InitialStory {
            self.error(format!(
                "{at}：{chars} 字あります。{MAX_LINE_CHARS} 字までにします（長い字幕は、読み終える前に次へ進む。セリフを分ける）"
            ));
        }
    }

    /// at は「スライド 1：screen 」の形。
    fn screen(&mut self, at: &str, screen: &Screen) {
        match screen.kind.as_str() {
            "html" | "terminal" => {
                if screen.body.trim().is_empty() {
                    self.error(format!("{at}の body が空です"));
                }
                if screen.kind == "html" && screen.body.to_lowercase().contains("<script") {
                    self.error(format!("{at}の HTML に script を書きません（スクリーンショットは見た目だけ）"));
                }
            }
            "image" => self.image(at, &screen.src),
            _ => self.error(format!("{at}の kind は html・terminal・image のどれかです")),
        }
    }

    fn image(&mut self, at: &str, src: &str) {
        if src.is_empty() || src.contains("://") || src.starts_with('/') || src.contains("..") {
            self.error(format!("{at}の src は、台本と同じフォルダーからの相対の場所で書きます（例：assets/top.png）"));
            return;
        }
        let image = image_path(self.script_path, src);
        if !self.files.exists(&image) {
            self.error(format!("{at}の画像 {image} がありません"));
        }
    }
}

/// 台本の src が指す画像のパス。src は、台本のフォルダーからの相対パス。
pub fn image_path(script_path: &str, src: &str) -> String {
    let folder = Path::new(script_path).parent().map(Path::to_string_lossy).unwrap_or_default();
    format!("{folder}/{src}")
}

/// 強調する場所の 1 つが、画面の中にあるか。無ければ理由を返す。
fn check_focus(focus: &str, screen: Option<&Screen>) -> Result<(), String> {
    let screen = screen.ok_or("このスライドに screen がありません")?;
    match screen.kind.as_str() {
        "html" => {
            let marked = ['"', '\''].iter().any(|quote| screen.body.contains(&format!("data-k={quote}{focus}{quote}")));
            if marked { Ok(()) } else { Err("画面の HTML に、その data-k がありません".into()) }
        }
        "terminal" => {
            let count = screen.body.lines().count();
            let (first, last) = focus.split_once('-').unwrap_or((focus, focus));
            match (first.parse::<usize>(), last.parse::<usize>()) {
                (Ok(first), Ok(last)) if 1 <= first && first <= last && last <= count => Ok(()),
                _ => Err(format!("端末の行の範囲で書きます（1〜{count}。例：2-3）")),
            }
        }
        _ => {
            // 100.5 までは、小数の丸めの違いとして受け付ける
            let numbers: Vec<f64> = focus.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            match numbers[..] {
                [left, top, width, height]
                    if numbers.iter().all(|x| (0.0..=100.0).contains(x)) && left + width <= 100.5 && top + height <= 100.5 =>
                {
                    Ok(())
                }
                _ => Err("画像に対する % で、左,上,幅,高さ を書きます（例：10,20,30,15）".into()),
            }
        }
    }
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `YYYY-MM-DD` の形で、月が 1〜12、日が 1〜31 か。暦にある日付かは見ない。
fn has_date_form(date: &str) -> bool {
    let within = |s: &str, digits: usize, max: u32| s.len() == digits && is_digits(s) && s.parse().is_ok_and(|n: u32| (1..=max).contains(&n));
    match date.split('-').collect::<Vec<_>>()[..] {
        [year, month, day] => year.len() == 4 && is_digits(year) && within(month, 2, 12) && within(day, 2, 31),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_form() {
        for good in ["2026-12-22", "2026-02-31", "0000-01-01"] {
            assert!(has_date_form(good), "{good}");
        }
        for bad in ["2026-13-01", "2026/12/22", "昨日", "2026-1-01", "2026-01-00", "2026-01-01-", "+026-01-01"] {
            assert!(!has_date_form(bad), "{bad}");
        }
    }

    #[test]
    fn focus_places() {
        let screen = |kind: &str, body: &str| Screen { kind: kind.into(), body: body.into(), ..Default::default() };
        let ok = |focus: &str, screen: &Screen| check_focus(focus, Some(screen)).is_ok();
        let terminal = screen("terminal", "a\nb\nc");
        assert!(ok("2-3", &terminal) && ok("1", &terminal) && !ok("3-4", &terminal) && !ok("3-2", &terminal) && !ok("0", &terminal));
        let html = screen("html", "<b data-k='a'></b><i data-k=\"b\"></i><i data-k=c></i>");
        assert!(ok("a", &html) && ok("b", &html) && !ok("c", &html));
        let image = screen("image", "");
        assert!(ok("50,50,50.5,50.5", &image) && !ok("50,50,50.6,50", &image) && !ok("1,2,3", &image) && !ok("1,2,3,x", &image));
        assert!(check_focus("a", None).is_err());
    }

    #[test]
    fn image_is_next_to_the_script() {
        assert_eq!(image_path("demo/product.yaml", "assets/a.png"), "demo/assets/a.png");
        assert_eq!(image_path("product.yaml", "a.png"), "/a.png");
    }
}

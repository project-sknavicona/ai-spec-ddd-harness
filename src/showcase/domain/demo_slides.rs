//! 台本から、再生するページの並びと、ページごとのセリフを決める。

use std::cmp::Reverse;

use super::demo_line::{Line, split_lines, spoken_ms};
use super::demo_script::{Chapter, DemoScript, Reading, Scene};
use super::speech::Speech;

/// ページの種類。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Page<'a> {
    /// 表紙
    Cover,
    /// 目次。章のある製品のデモだけにある
    Contents,
    /// 章の始め。number は 1 から数える
    ChapterStart { number: usize, chapter: &'a Chapter },
    /// スライド。number は 1 から数える。part は章のある製品のデモだけにある
    Scene { number: usize, scene: &'a Scene, part: Option<Part> },
}

/// スライドが、章のどこにあるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// 最初の章より前
    Opening,
    Chapter(usize),
    /// 章に入らない、最初の章より後のスライド
    Closing,
}

impl Part {
    /// 画面に出す名前。
    pub fn label(self) -> String {
        match self {
            Part::Opening => "はじめに".into(),
            Part::Chapter(number) => format!("第 {number} 章"),
            Part::Closing => "最後に".into(),
        }
    }
}

/// 再生するページ 1 枚。
#[derive(Debug, Clone, PartialEq)]
pub struct Slide<'a> {
    pub page: Page<'a>,
    /// 話すセリフ。say には、読み上げる文が必ず入っている
    pub lines: Vec<Line>,
    /// 話し終えてから、スライドの seconds まで待つ時間（ミリ秒）
    pub extra_ms: i64,
}

/// 目次の項目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentsItem {
    /// 「はじめに」「第 N 章」「最後に」
    pub label: String,
    pub title: String,
}

impl DemoScript {
    /// ページを、再生する順に並べる。
    pub fn slides(&self) -> Vec<Slide<'_>> {
        let pages = self.pages();
        let contents = contents(&pages);
        pages.into_iter().map(|page| self.slide(page, &contents)).collect()
    }

    /// 目次の項目。目次の無いデモでは空。
    pub fn contents(&self) -> Vec<ContentsItem> {
        contents(&self.pages())
    }

    /// 音声の無いときに、通して再生するおよその長さ（秒。切り上げる）。
    pub fn seconds(&self) -> i64 {
        let total: i64 = self.slides().iter().map(|slide| spoken_ms(&slide.lines) + slide.extra_ms).sum();
        (total + 999) / 1000
    }

    /// 読み上げる文のすべて。ページとセリフの順で、同じ文も重ねて返す。
    pub fn speeches(&self) -> Vec<Speech> {
        let voice = self.effective_voice();
        self.slides().iter().flat_map(|slide| &slide.lines).map(|line| voice.speech(&line.say)).collect()
    }

    fn pages(&self) -> Vec<Page<'_>> {
        let mut pages = vec![Page::Cover];
        let (mut chapters, mut previous) = (0, "");
        for (at, scene) in self.scenes.iter().enumerate() {
            let is_new = self.kind().is_product() && !scene.story.is_empty() && scene.story != previous;
            if let Some(chapter) = self.chapters.iter().find(|c| is_new && c.story == scene.story) {
                chapters += 1;
                pages.push(Page::ChapterStart { number: chapters, chapter });
            }
            previous = &scene.story;
            let part = match (scene.story.is_empty(), chapters) {
                (true, 0) => Some(Part::Opening),
                (true, _) => Some(Part::Closing),
                (false, 0) => None,
                (false, number) => Some(Part::Chapter(number)),
            };
            pages.push(Page::Scene { number: at + 1, scene, part });
        }
        if chapters > 0 {
            pages.insert(1, Page::Contents);
        } else {
            for page in &mut pages {
                if let Page::Scene { part, .. } = page {
                    *part = None;
                }
            }
        }
        pages
    }

    fn slide<'a>(&self, page: Page<'a>, contents: &[ContentsItem]) -> Slide<'a> {
        let mut lines = match page {
            Page::Cover => self.cover_lines(),
            Page::Contents => contents_lines(contents),
            Page::ChapterStart { chapter, .. } => {
                let mut lines = vec![Line::of(with_period(&chapter.title))];
                lines.extend(split_lines(&chapter.narration, &chapter.say));
                lines
            }
            Page::Scene { scene, .. } => scene.spoken(),
        };
        for line in &mut lines {
            if line.say.trim().is_empty() {
                line.say = apply_readings(&self.readings, &line.text);
            }
        }
        let extra_ms = match page {
            Page::Scene { scene, .. } => (scene.seconds * 1000 - spoken_ms(&lines)).max(0),
            _ => 0,
        };
        Slide { page, lines, extra_ms }
    }

    /// 表紙：題と要約を 1 文ずつ話す。要約の N 番目の文では、その文を強調する（`s:N`。0 から数える）。
    fn cover_lines(&self) -> Vec<Line> {
        let mut lines = split_lines(&format!("{}{}", with_period(&self.title), self.summary), &self.say);
        for (at, line) in lines.iter_mut().skip(1).enumerate() {
            line.focus = format!("s:{at}");
        }
        lines
    }
}

/// 目次：項目を 1 つずつ話し、その項目を強調する（`li:N`。0 から数える）。
fn contents_lines(contents: &[ContentsItem]) -> Vec<Line> {
    let mut lines = vec![Line::of("このデモは、次の順に紹介します。")];
    lines.extend(contents.iter().enumerate().map(|(at, item)| Line {
        focus: format!("li:{at}"),
        ..Line::of(format!("{}、{}", item.label.replace(' ', ""), with_period(&item.title)))
    }));
    lines
}

fn contents(pages: &[Page]) -> Vec<ContentsItem> {
    let is_chapter = |page: &Page| matches!(page, Page::ChapterStart { .. });
    let (Some(first), Some(last)) = (pages.iter().position(is_chapter), pages.iter().rposition(is_chapter)) else { return vec![] };
    // 章の外のスライドは、題をまとめて 1 つの項目にする
    let outside = |pages: &[Page], part: Part| {
        let titles: Vec<&str> = pages
            .iter()
            .filter_map(|page| match page {
                Page::Scene { scene, .. } if scene.story.is_empty() => Some(scene.title.as_str()),
                _ => None,
            })
            .collect();
        (!titles.is_empty()).then(|| ContentsItem { label: part.label(), title: titles.join("・") })
    };
    let chapters = pages.iter().filter_map(|page| match page {
        Page::ChapterStart { number, chapter } => Some(ContentsItem { label: Part::Chapter(*number).label(), title: chapter.title.clone() }),
        _ => None,
    });
    let opening = outside(&pages[..first], Part::Opening);
    opening.into_iter().chain(chapters).chain(outside(&pages[last..], Part::Closing)).collect()
}

fn with_period(text: &str) -> String {
    format!("{}。", text.trim().trim_end_matches('。'))
}

/// 字幕の用語を読みに替える。同じ位置では、長い用語を選ぶ。
fn apply_readings(readings: &[Reading], text: &str) -> String {
    let mut readings: Vec<&Reading> = readings.iter().filter(|r| !r.word.is_empty()).collect();
    readings.sort_by_key(|r| Reverse(r.word.chars().count()));
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let found = readings.iter().find(|r| rest.starts_with(&r.word));
        match found {
            Some(reading) => out.push_str(&reading.say),
            None => out.push(c),
        }
        rest = &rest[found.map_or(c.len_utf8(), |r| r.word.len())..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(title: &str, story: &str) -> Scene {
        Scene { title: title.into(), story: story.into(), narration: "n".into(), ..Default::default() }
    }

    fn product(stories: &[&str], chapters: &[&str]) -> DemoScript {
        DemoScript {
            kind: "product".into(),
            title: "題".into(),
            scenes: stories.iter().map(|story| scene(&format!("t{story}"), story)).collect(),
            chapters: chapters.iter().map(|story| Chapter { story: story.to_string(), title: format!("c{story}"), ..Default::default() }).collect(),
            ..Default::default()
        }
    }

    fn parts(script: &DemoScript) -> Vec<String> {
        let name = |slide: &Slide| match slide.page {
            Page::Cover => "表紙".to_string(),
            Page::Contents => "目次".into(),
            Page::ChapterStart { number, .. } => format!("章 {number}"),
            Page::Scene { number, part, .. } => format!("{number}:{}", part.map(Part::label).unwrap_or_default()),
        };
        script.slides().iter().map(name).collect()
    }

    #[test]
    fn chapters_start_where_the_story_changes() {
        let script = product(&["", "A", "A", "", "B", ""], &["B", "A"]);
        assert_eq!(parts(&script), ["表紙", "目次", "1:はじめに", "章 1", "2:第 1 章", "3:第 1 章", "4:最後に", "章 2", "5:第 2 章", "6:最後に"]);
        // 章と章の間のスライドは、目次に出ない
        let contents: Vec<String> = script.contents().into_iter().map(|i| i.label + "=" + &i.title).collect();
        assert_eq!(contents, ["はじめに=t", "第 1 章=cA", "第 2 章=cB", "最後に=t"]);
    }

    #[test]
    fn no_chapters_no_parts() {
        assert_eq!(parts(&product(&["", "A"], &[])), ["表紙", "1:", "2:"]);
        let story = DemoScript { kind: "story".into(), ..product(&["A"], &["A"]) };
        assert_eq!(parts(&story), ["表紙", "1:"]);
    }

    #[test]
    fn longest_reading_wins_and_say_is_kept() {
        let mut script = product(&[""], &[]);
        script.readings = [("督促", "とくそく"), ("督促状", "とくそくじょう"), ("", "x")].map(|(w, s)| Reading { word: w.into(), say: s.into() }).to_vec();
        script.scenes[0].lines = vec![Line::of("督促状と督促"), Line { say: "督促".into(), ..Line::of("a") }];
        let says: Vec<String> = script.slides()[1].lines.iter().map(|l| l.say.clone()).collect();
        assert_eq!(says, ["とくそくじょうととくそく", "督促"]);
    }

    #[test]
    fn length_waits_for_seconds() {
        let mut script = product(&[""], &[]);
        script.title = String::new();
        // 表紙は「。」だけで、1200 + 350 ミリ秒
        script.scenes[0].lines = vec![Line::of("あ".repeat(50))];
        assert_eq!(script.seconds(), 10);
        script.scenes[0].seconds = 9;
        assert_eq!((script.seconds(), script.slides()[1].extra_ms), (11, 1150));
    }
}

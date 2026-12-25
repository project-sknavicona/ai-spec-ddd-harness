//! ストーリーの図：要望、できるようになったこと、担当する部分、後から変えたことのつながり。

use std::collections::{BTreeMap, BTreeSet};

use super::context_view::context_title;
use super::escape::esc;
use super::figure::spoken::{line, span};
use super::figure::{FIGURE_CSS, FIGURE_JS, MovingFigure};
use super::frame::PAGE_CSS;
use crate::showcase::domain::materials::Materials;
use crate::specification::domain::change::Change;
use crate::specification::domain::feature::Feature;
use crate::specification::domain::story::Story;

const STORY_CSS: &str = include_str!("story.css");

/// 図に並べる変更の数の上限。ほかは件数だけを出し、図を縦に伸ばさない。
const SHOWN_CHANGES: usize = 3;

/// 設計資料と同じ見た目と動きの、案内の無いページ。css は、このページだけの見た目。
pub fn story_page_shell(title: &str, css: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><style>{PAGE_CSS}{FIGURE_CSS}{STORY_CSS}{css}</style></head><body><main class=\"solo\">{body}</main><script>{FIGURE_JS}</script></body></html>\n",
        esc(title)
    )
}

/// テストの結果の数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TestCounts {
    pub passed: usize,
    pub failed: usize,
    pub all: usize,
}

impl TestCounts {
    /// 機能仕様の受入基準の結果を数える。results は、受入基準の ID と結果の名前。
    pub fn of(f: &Feature, results: &BTreeMap<String, String>) -> TestCounts {
        let count = |name: &str| f.acceptance.iter().filter(|a| results.get(&a.id).is_some_and(|result| result == name)).count();
        TestCounts { passed: count("pass"), failed: count("fail"), all: f.acceptance.len() }
    }

    /// 初めて読む人の言葉で書いた結果。要望の一覧・要望のページ・図のどれも、この文を使う。
    pub fn text(self) -> String {
        let TestCounts { passed, failed, all } = self;
        let rest = all.saturating_sub(passed + failed);
        match (all, failed) {
            (0, _) => "テストはまだありません".into(),
            (_, 0) if passed == 0 => format!("テスト {all} 件（まだ合格していません）"),
            (_, 0) if passed == all => format!("テスト {all} 件すべて合格"),
            (_, 0) => format!("テスト {all} 件のうち {passed} 件が合格（まだ確認していない {rest} 件）"),
            _ if rest == 0 => format!("テスト {all} 件のうち {passed} 件が合格（不合格 {failed} 件）"),
            _ => format!("テスト {all} 件のうち {passed} 件が合格（不合格 {failed} 件・まだ確認していない {rest} 件）"),
        }
    }
}

/// 図に並べるもの。
struct StoryView<'a> {
    given: &'a Materials,
    results: &'a BTreeMap<String, String>,
    stories: Vec<&'a Story>,
    features: Vec<&'a Feature>,
    /// 新しい順の、図に並べる変更
    changes: Vec<&'a Change>,
    all_changes: usize,
}

/// ストーリーの図。ids は、図に並べるストーリーの ID。1 つも無ければ空。
pub fn story_figure(given: &Materials, ids: &[String], results: &BTreeMap<String, String>) -> String {
    let spec = &given.spec;
    let stories: Vec<&Story> = ids.iter().filter_map(|id| spec.stories.iter().map(|d| &d.value).find(|story| story.id == *id)).collect();
    if stories.is_empty() {
        return String::new();
    }
    let is_shown = |id: &String| stories.iter().any(|story| story.id == *id);
    let features = spec.features.iter().map(|d| &d.value).filter(|f| f.stories.iter().any(is_shown)).collect();
    let mut changes: Vec<&Change> = spec.changes.iter().map(|d| &d.value).filter(|change| is_shown(&change.story)).collect();
    let all_changes = changes.len();
    changes.sort_by(|a, b| b.id.cmp(&a.id));
    changes.truncate(SHOWN_CHANGES);
    StoryView { given, results, stories, features, changes, all_changes }.figure()
}

/// ストーリーの題名。無ければ、したいこと。
fn story_title(story: &Story) -> &str {
    if story.title.is_empty() { &story.want } else { &story.title }
}

fn contexts_of(f: &Feature) -> BTreeSet<&str> {
    f.requirements.iter().filter_map(|r| r.touches.as_ref()).map(|touches| touches.context.as_str()).filter(|context| !context.is_empty()).collect()
}

/// 終わりの「。」を除く。読み上げる文の途中に入れるため。
fn without_period(text: &str) -> &str {
    text.trim_end_matches('。')
}

/// 列と、その箱の説明（図の要素のキーと HTML）。
type Column = (String, Vec<(String, String)>);

impl StoryView<'_> {
    fn figure(&self) -> String {
        let parts = self.parts();
        let columns = [self.stories_column(), self.features_column(), self.parts_column(&parts)];
        let stage: String = columns.iter().map(|(html, _)| html.as_str()).collect();
        MovingFigure {
            layers: self.layers(parts.len()),
            stage: format!("<div class=\"sfig\">{stage}</div>"),
            hint: "箱に<b>マウスを載せる</b>と、関連する箱が強調表示され、ここに説明が出ます。<b>押す</b>と、説明が出たままになります。「▶ 順に見せる」を押すと、左から順に説明します。".into(),
            notes: columns.into_iter().flat_map(|(_, notes)| notes).collect(),
            caption: "左から、要望、できるようになったこと、担当する部分です。".into(),
            ..MovingFigure::default()
        }
        .html()
    }

    /// 担当する部分（コンテキスト）と、そこで動く機能。
    fn parts(&self) -> BTreeMap<&str, Vec<&Feature>> {
        let mut parts: BTreeMap<&str, Vec<&Feature>> = BTreeMap::new();
        for f in &self.features {
            contexts_of(f).into_iter().for_each(|context| parts.entry(context).or_default().push(f));
        }
        parts
    }

    fn line(&self, display: &str, say: &str) -> String {
        line(self.given, display, say)
    }

    fn stories_column(&self) -> Column {
        let (mut html, mut notes) = (String::from("<div class=\"sfig-col\"><div class=\"sfig-h\">要望</div>"), vec![]);
        for story in &self.stories {
            let Story { id, who, want, so_that, questions, .. } = story;
            let features: Vec<String> = self.features.iter().filter(|f| f.stories.contains(id)).map(|f| format!("f:{}", f.id)).collect();
            let count = features.len();
            let changes = self.changes.iter().filter(|change| change.story == *id).map(|change| format!("x:{}", change.id));
            let related: Vec<String> = features.into_iter().chain(changes).collect();
            html.push_str(&format!(
                "<div class=\"sfig-b sfig-s\" data-l=\"1\" data-k=\"s:{} {}\"><b>{}</b><div><span class=\"w\">使う人</span>{}</div><div><span class=\"w\">したいこと</span>{}</div><div><span class=\"w\">理由</span>{}</div></div>",
                esc(id),
                esc(&related.join(" ")),
                esc(story_title(story)),
                esc(who),
                esc(want),
                esc(so_that)
            ));
            let decided = match questions.len() {
                0 => String::new(),
                count => self.line(&format!("作りながら決めたこと：{count} 件"), &format!("作りながら、{count}件のことを決めました。")),
            };
            let note = [
                "<div class=\"ist\">要望</div>".to_string(),
                self.line(&format!("使う人：<b>{}</b>", esc(who)), &format!("使う人は、{who}です。")),
                self.line(&format!("したいこと：<b>{}</b>", esc(want)), &format!("{}。", without_period(want))),
                self.line(&format!("理由：{}", esc(so_that)), &format!("理由は、{}です。", without_period(so_that).trim_end_matches("から"))),
                decided,
                self.line(&format!("できるようになったこと：{count} 件"), &format!("この要望から、{count}件のことができるようになりました。")),
            ];
            notes.push((format!("s:{id}"), note.concat()));
        }
        (html + "</div>", notes)
    }

    fn features_column(&self) -> Column {
        let (mut html, mut notes) = (String::from("<div class=\"sfig-col\"><div class=\"sfig-h\" data-l=\"2\">できるようになったこと</div>"), vec![]);
        for f in &self.features {
            let counts = TestCounts::of(f, self.results);
            let (class, warning) = match counts {
                TestCounts { failed: 1.., .. } => ("bad", " data-warn"),
                TestCounts { passed, all: all @ 1.., .. } if passed == all => ("", ""),
                _ => ("none", ""),
            };
            let stories = f.stories.iter().filter(|id| self.stories.iter().any(|story| story.id == **id)).map(|id| format!("s:{id}"));
            let related: Vec<String> = stories.chain(contexts_of(f).into_iter().map(|context| format!("c:{context}"))).collect();
            html.push_str(&format!(
                "<div class=\"sfig-b sfig-f\" data-l=\"2\" data-k=\"f:{} {}\"{warning}><b>{}</b><br><span class=\"sfig-r {class}\" data-l=\"4\">{}</span></div>",
                esc(&f.id),
                esc(&related.join(" ")),
                esc(&f.title),
                counts.text()
            ));
            let parts: Vec<String> = contexts_of(f).into_iter().map(|context| context_title(self.given, context)).collect();
            let note = [
                "<div class=\"ist\">できるようになったこと</div>".to_string(),
                self.line(&format!("<b>{}</b>", esc(&f.title)), &format!("{}。", f.title)),
                self.line(&format!("担当する部分：{}", esc(&parts.join("・"))), &format!("担当するのは、{}です。", parts.join("と"))),
                self.line(&counts.text(), &format!("{}です。", counts.text().replace(' ', ""))),
            ];
            notes.push((format!("f:{}", f.id), note.concat()));
        }
        if self.features.is_empty() {
            html.push_str("<div class=\"sfig-b\" data-l=\"2\"><small>まだ作っていません</small></div>");
        }
        (html + "</div>", notes)
    }

    fn parts_column(&self, parts: &BTreeMap<&str, Vec<&Feature>>) -> Column {
        let (mut html, mut notes) = (String::from("<div class=\"sfig-col\"><div class=\"sfig-h\" data-l=\"3\">担当する部分</div>"), vec![]);
        for (context, features) in parts {
            let title = context_title(self.given, context);
            let related: Vec<String> = features.iter().map(|f| format!("f:{}", f.id)).collect();
            html.push_str(&format!(
                "<div class=\"sfig-b sfig-c\" data-l=\"3\" data-k=\"c:{} {}\"><b>{}</b></div>",
                esc(context),
                esc(&related.join(" ")),
                esc(&title)
            ));
            let names: Vec<&str> = features.iter().map(|f| f.title.as_str()).collect();
            let note = [
                "<div class=\"ist\">担当する部分（設計資料では「業務の区切り」と呼びます）</div>".to_string(),
                self.line(&format!("<b>{}</b>", esc(&title)), &format!("{title}。")),
                self.line(&format!("担当していること：{}", esc(&names.join("・"))), &format!("ここで、{}件のことを担当しています。", features.len())),
            ];
            notes.push((format!("c:{context}"), note.concat()));
        }
        if !self.changes.is_empty() {
            html.push_str("<div class=\"sfig-h\" data-l=\"4\">後から変えたこと</div>");
        }
        for change in &self.changes {
            html.push_str(&format!(
                "<div class=\"sfig-b sfig-x\" data-l=\"4\" data-k=\"x:{} s:{}\"><b>{}</b></div>",
                esc(&change.id),
                esc(&change.story),
                esc(&change.title)
            ));
            let note = [
                "<div class=\"ist\">後から変えたこと</div>".to_string(),
                self.line(&format!("<b>{}</b>", esc(&change.title)), &format!("{}。", change.title)),
                self.line(&esc(&change.rationale), &format!("{}。", without_period(&change.rationale))),
            ];
            notes.push((format!("x:{}", change.id), note.concat()));
        }
        if self.all_changes > self.changes.len() {
            html.push_str(&format!("<div class=\"sfig-h\" data-l=\"4\">ほかに {} 件</div>", self.all_changes - self.changes.len()));
        }
        (html + "</div>", notes)
    }

    /// 番号のボタンの名前と、その範囲の説明。
    fn layers(&self, parts: usize) -> Vec<(String, String)> {
        let given = self.given;
        let subject = match self.stories.as_slice() {
            [story] => format!("「{}」", story_title(story)),
            stories => format!("{} つの要望", stories.len()),
        };
        let counts = self.features.iter().map(|f| TestCounts::of(f, self.results));
        let (passed, all) = counts.fold((0, 0), |(passed, all), counts| (passed + counts.passed, all + counts.all));
        let changes = |text: String| if self.changes.is_empty() { String::new() } else { text };
        let features = self.features.len();
        vec![
            (
                "要望".into(),
                span(
                    given,
                    &format!("左の列が、使う人の要望です。{}について、使う人・したいこと・理由を書いています。", esc(&subject)),
                    &format!("左の列が、使う人の要望です。{subject}について、使う人、したいこと、理由を書いています。"),
                ),
            ),
            (
                "できること".into(),
                span(
                    given,
                    &format!("真ん中の列が、要望から<b>できるようになったこと {features} 件</b>です。"),
                    &format!("真ん中の列が、要望からできるようになったこと、{features}件です。"),
                ),
            ),
            (
                "担当".into(),
                span(
                    given,
                    &format!("右の列が、それを<b>担当する部分 {parts} つ</b>です。製品の中は、役割ごとに分かれています。"),
                    &format!("右の列が、それを担当する部分、{parts}つです。製品の中は、役割ごとに分かれています。"),
                ),
            ),
            (
                "テスト".into(),
                span(
                    given,
                    &format!(
                        "動きは、テストで確認しています。{all} 件のうち <b>{passed} 件</b>が合格です。{}",
                        changes(format!("後から変えたことは {} 件です。", self.all_changes))
                    ),
                    &format!("動きは、テストで確認しています。{all}件のうち、{passed}件が合格です。{}", changes(format!("後から変えたことは{}件です。", self.all_changes))),
                ),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::TestCounts;

    #[test]
    fn test_counts_say_what_is_not_checked_yet() {
        let text = |passed, failed, all| TestCounts { passed, failed, all }.text();
        assert_eq!(text(13, 1, 16), "テスト 16 件のうち 13 件が合格（不合格 1 件・まだ確認していない 2 件）");
        assert_eq!(text(3, 0, 3), "テスト 3 件すべて合格");
        assert_eq!(text(0, 0, 3), "テスト 3 件（まだ合格していません）");
        assert_eq!(text(0, 0, 0), "テストはまだありません");
    }
}

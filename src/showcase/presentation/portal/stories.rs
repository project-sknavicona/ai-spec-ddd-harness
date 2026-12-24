//! 要望の一覧のページ。

use super::{Section, portal_page, product_name, story_title, wish};
use crate::showcase::application::viewed_project::{ResultsTime, TestResults};
use crate::showcase::domain::materials::Materials;
use crate::showcase::domain::shown_date::japanese_date;
use crate::showcase::presentation::explain::escape::{esc, url_path};
use crate::showcase::presentation::explain::story::{TestCounts, story_figure};
use crate::specification::domain::feature::Feature;
use crate::specification::domain::story::Story;

/// コミットの ID を画面に出す長さ。
pub(super) const SHOWN_COMMIT: usize = 10;
/// コミットしていない変更がある状態で確認したことの断り。
pub(super) const UNCOMMITTED: &str = "保存（コミット）していない変更がある状態で確認した結果なので、今の内容の結果とは限りません";

pub fn stories_page(given: &Materials, tested: &TestResults) -> String {
    let stories: Vec<&Story> = given.spec.stories.iter().map(|story| &story.value).collect();
    let mut body = format!(
        "<div class=\"read\"><h1>要望</h1><p class=\"lead\">{} を作るきっかけになった要望です。<br>使う人が、何に困っていて、何をしたいと思ったのかを書いています。<br>要望を選ぶと、何ができるようになったかを読めます。</p>",
        esc(product_name(given))
    );
    body.push_str(&if stories.is_empty() { "<div class=\"box mute\">要望はまだありません</div>".to_string() } else { results_note(tested) });
    let cards: String = stories.iter().map(|story| card(given, story, tested)).collect();
    body.push_str(&format!("<div class=\"cards one\">{cards}</div>"));
    if !stories.is_empty() {
        let ids: Vec<String> = stories.iter().map(|story| story.id.clone()).collect();
        body.push_str("<h2>要望と、できるようになったことの対応</h2>");
        body.push_str(&story_figure(given, &ids, &tested.results));
    }
    let loose: Vec<String> = given.spec.features.iter().filter(|f| f.value.stories.is_empty()).map(|f| esc(&f.value.title)).collect();
    if !loose.is_empty() {
        body.push_str(&format!("<h2>どの要望にも対応していない機能</h2><div class=\"box\">{}</div>", loose.join("<br>")));
    }
    portal_page("要望", Section::Stories, &(body + "</div>"))
}

fn card(given: &Materials, story: &Story, tested: &TestResults) -> String {
    let features = features_of(given, story);
    let counts = features.iter().map(|feature| TestCounts::of(feature, &tested.results)).fold(TestCounts::default(), |sum, counts| TestCounts {
        passed: sum.passed + counts.passed,
        failed: sum.failed + counts.failed,
        all: sum.all + counts.all,
    });
    format!(
        "<a class=\"card\" href=\"/st/{}\"><h2>{}</h2><div>{}</div><p style=\"margin-top:10px\"><span class=\"tag\">できるようになったこと {} 件</span><span class=\"tag\">{}</span></p></a>",
        url_path(&story.id),
        esc(story_title(story)),
        wish(story),
        features.len(),
        counts.text()
    )
}

/// 要望に応える機能。
pub(super) fn features_of<'a>(given: &'a Materials, story: &Story) -> Vec<&'a Feature> {
    given.spec.features.iter().map(|feature| &feature.value).filter(|feature| feature.stories.contains(&story.id)).collect()
}

/// テストの結果が、今の内容のものでないときの断り。初めて読む人に向けて、受領証という語を使わずに書く。
pub(super) fn results_note(tested: &TestResults) -> String {
    let note = match &tested.time {
        ResultsTime::Current | ResultsTime::Never => return String::new(),
        ResultsTime::Uncommitted => format!("{UNCOMMITTED}。"),
        ResultsTime::Earlier { commit, at } => format!(
            "{}に確認したとき（コミット {}）のものです。その後に変えた内容では、まだ確認していません。",
            esc(&japanese_date(at)),
            esc(&commit.chars().take(SHOWN_COMMIT).collect::<String>())
        ),
    };
    format!("<p class=\"mute\">テストの結果は、{note}</p>")
}

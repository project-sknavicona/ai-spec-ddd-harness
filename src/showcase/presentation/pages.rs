//! 資料のページ。サーバーと zip の両方が、ここで作ったページを使う。

use super::explain::detail::{compared_page, detail_page};
use super::explain::escape::{esc, url_path};
use super::explain::figure::system::system_overview;
use super::explain::frame::{link_to_combined_sheet, with_notice};
use super::explain::id_tips::with_id_tips;
use super::explain::index::{IndexRow, Snapshot, index_page};
use super::explain::labels::{bundle_title, with_no};
use super::explain::overview::overview_page;
use super::explain::page_map::map_page;
use super::explain::parts::{EVERYTHING, detail_href, detail_parts, overview_href, raw_href, sheet_href};
use super::explain::record_pages::{decision_page, raw_page, visual_page};
use super::explain::search::{Entry, entries, index_js};
use super::explain::sheet::checks::checks_page;
use super::explain::sheet::combined::combined_sheet;
use super::explain::sheet::sheet_page;
use super::explain::writer::Rendered;
use super::portal::demos::demos_page;
use super::portal::stories::stories_page;
use super::portal::story_page::story_page;
use super::portal::top::top_page;
use super::portal::with_top_bar;
use crate::showcase::application::explain::visual_files;
use crate::showcase::application::viewed_project::ViewedProject;
use crate::showcase::domain::demo_shelf::{ShelfRow, shelf};
use crate::showcase::domain::materials::{Materials, StageMaterial};
use crate::specification::domain::bundle::{BundleName, Stage, bundle_names};

/// 仕様の全体像へ戻るリンク。
const BACK: &str = "<a href=\"/\">← 仕様の全体像</a>";

/// ページ 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub html: String,
    /// 求められた資料があったか
    pub is_found: bool,
}

impl Page {
    pub fn found(html: String) -> Page {
        Page { html, is_found: true }
    }

    /// 求められた資料が無い。
    fn missing(reason: &str) -> Page {
        Page { html: error_page(reason), is_found: false }
    }
}

/// 資料を作れない理由だけのページ。
pub fn error_page(reason: &str) -> String {
    format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><title>sdh explain</title></head><body><p>{BACK}</p><p>{}</p></body></html>",
        esc(reason)
    )
}

/// 今の案件のページ。
pub struct Pages<'a> {
    pub project: &'a ViewedProject,
}

impl Pages<'_> {
    pub fn bundles(&self) -> Vec<BundleName> {
        bundle_names(&self.project.loaded.spec)
    }

    pub fn top(&self) -> String {
        top_page(self.project.summary(), &self.project.demos())
    }

    pub fn stories(&self) -> String {
        stories_page(self.project.summary(), &self.project.test_results())
    }

    pub fn story(&self, id: &str) -> Page {
        let made = self.with_shelf(|shelf| story_page(self.project.summary(), id, shelf, &self.project.test_results()));
        Page { is_found: made.is_ok(), html: made.unwrap_or_else(|page| page) }
    }

    pub fn demos(&self) -> String {
        self.with_shelf(|shelf| demos_page(self.project.summary(), shelf))
    }

    /// 並べたデモの一覧を渡して、ページを作る。
    fn with_shelf<T>(&self, make: impl FnOnce(&[ShelfRow]) -> T) -> T {
        let demos = self.project.demos();
        let stories: Vec<&str> = self.project.loaded.spec.stories.iter().map(|story| story.value.id.as_str()).collect();
        make(&shelf(&demos, &stories, &self.project.changed_stories()))
    }

    /// 仕様の全体像。
    pub fn index(&self) -> String {
        let given = self.project.materials();
        let row = |name: &BundleName| {
            let sheet = given.stage(name).and_then(|stage| self.sheet_of(stage).ok());
            IndexRow::new(given, name, sheet.as_ref())
        };
        let rows: Vec<IndexRow> = self.bundles().iter().map(row).collect();
        let moment = self.project.moment();
        let at = Snapshot { at: moment.at, commit: moment.commit, branch: moment.branch, dirty: moment.is_dirty, tested: moment.is_tested };
        index_page(given, &rows, &at)
    }

    fn sheet_of(&self, stage: &StageMaterial) -> Result<Rendered, String> {
        let base = self.project.baseline(stage)?;
        Ok(sheet_page(self.project.materials(), stage, base.as_deref()))
    }

    /// 工程成果物 1 つの、要判断事項の一覧。
    pub fn sheet(&self, bundle: &str) -> Page {
        self.of_stage(bundle, |stage| self.sheet_html(stage))
    }

    fn sheet_html(&self, stage: &StageMaterial) -> String {
        self.sheet_of(stage).map_or_else(|reason| error_page(&reason), |sheet| with_notice(&sheet.html, BACK))
    }

    /// 全工程の要判断事項の一覧。変更要求は、別のページにする。
    pub fn decisions(&self) -> String {
        let given = self.project.materials();
        let names = self.bundles().into_iter().filter(|name| name.stage() != Stage::Change);
        // 資料を作れない工程には、一覧の代わりに理由を出す
        let without_files = |name| StageMaterial { name, points: vec![], files: vec![], verified: None, resolutions: vec![] };
        let stages: Vec<(StageMaterial, String)> = names
            .map(|name| {
                let page = self.sheet(&name.to_string()).html;
                (given.stage(&name).cloned().unwrap_or_else(|| without_files(name)), page)
            })
            .collect();
        combined_sheet(given, &stages.iter().map(|(stage, page)| (stage, page.clone())).collect::<Vec<_>>())
    }

    /// 工程成果物と、その全文のページの分け方の鍵。資料を作れない工程成果物では空。
    pub fn parts(&self) -> Vec<(BundleName, Vec<String>)> {
        let given = self.project.materials();
        let keys = |name: &BundleName| given.stage(name).map(|stage| detail_parts(given, stage).into_iter().map(|part| part.key).collect()).unwrap_or_default();
        self.bundles().into_iter().map(|name| (name.clone(), keys(&name))).collect()
    }

    pub fn checks(&self, bundle: &str) -> Page {
        self.of_stage(bundle, |stage| {
            let title = format!("{}要判断事項と要約", with_no(&bundle_title(&stage.name)));
            let links = format!("{BACK}　<a href=\"{}\">{} →</a>", sheet_href(&stage.name), esc(&title));
            with_notice(&checks_page(self.project.materials(), stage), &links)
        })
    }

    /// 全文の一部。part が空なら、最初の部分。
    pub fn detail(&self, bundle: &str, part: &str) -> Page {
        let given = self.project.materials();
        let found = match self.project.stage(bundle) {
            Ok(found) => found,
            Err(reason) => return Page::missing(&reason),
        };
        let stage = &*found;
        let parts = detail_parts(given, stage);
        let part = if part.is_empty() { parts.first().map_or("", |first| &first.key) } else { part };
        if part != EVERYTHING && parts.iter().all(|shown| shown.key != part) {
            return Page::missing(&format!("{bundle} に、詳細 {part} はありません"));
        }
        let base = self.project.baseline(stage);
        Page::found(base.map_or_else(|reason| error_page(&reason), |base| compared_page(given, stage, part, base.as_deref()).html))
    }

    pub fn overview(&self, bundle: &str) -> Page {
        self.of_stage(bundle, |stage| overview_page(self.project.materials(), stage))
    }

    pub fn raw(&self, bundle: &str) -> Page {
        self.of_stage(bundle, raw_page)
    }

    fn of_stage(&self, bundle: &str, make: impl FnOnce(&StageMaterial) -> String) -> Page {
        self.project.stage(bundle).map_or_else(|reason| Page::missing(&reason), |stage| Page::found(make(&stage)))
    }

    pub fn adr(&self, id: &str) -> String {
        decision_page(self.project.summary(), id)
    }

    pub fn map(&self) -> String {
        map_page(self.project.materials())
    }

    /// AI の目視の結果。仕様を読めなくても作れる。
    pub fn visual(root: &std::path::Path) -> String {
        visual_page(&Materials { visual_files: visual_files(root), ..Materials::default() })
    }

    /// すべてのページの URL と HTML。[`Pages::finished`] で仕上げる前のもの。
    pub fn all(&self) -> Vec<(String, String)> {
        let mut pages = vec![
            ("/".to_string(), self.top()),
            ("/st/".to_string(), self.stories()),
            ("/demo/".to_string(), self.demos()),
            ("/spec/".to_string(), self.index()),
            ("/j/".to_string(), self.decisions()),
            ("/m/".to_string(), self.map()),
            ("/v/".to_string(), Pages::visual(&self.project.loaded.root)),
        ];
        for (name, parts) in self.parts() {
            let bundle = name.to_string();
            pages.push(if name.stage() == Stage::Change {
                (sheet_href(&name), self.sheet(&bundle).html)
            } else {
                (overview_href(&name), self.overview(&bundle).html)
            });
            pages.extend(parts.iter().map(|part| (detail_href(&name, part, ""), self.detail(&bundle, part).html)));
            pages.push((raw_href(&name), self.raw(&bundle).html));
            pages.push((format!("/c/{}", url_path(&bundle)), self.checks(&bundle).html));
        }
        pages.extend(self.project.adr_ids().into_iter().map(|id| (format!("/a/{id}"), self.adr(&id))));
        let stories = &self.project.loaded.spec.stories;
        pages.extend(stories.iter().map(|story| &story.value.id).map(|id| (format!("/st/{}", url_path(id)), self.story(id).html)));
        pages
    }

    /// zip に入れる図の読み上げを集めるページ。
    pub fn with_figures(&self) -> Vec<String> {
        let mut pages = vec![self.index(), self.map(), self.stories(), self.demos()];
        pages.extend(self.project.loaded.spec.stories.iter().map(|story| self.story(&story.value.id).html));
        for (name, parts) in self.parts() {
            let bundle = name.to_string();
            pages.extend([self.sheet(&bundle).html, self.overview(&bundle).html]);
            pages.extend(parts.iter().map(|part| self.detail(&bundle, part).html));
        }
        pages
    }

    /// 仕様の図の読み上げだけを集めるページ。読みを調べるのに使い、基点とは比べない。
    pub fn with_spec_figures(&self) -> Vec<String> {
        let given = self.project.materials();
        let mut pages = vec![self.map(), system_overview(given)];
        for stage in given.stages.iter().filter(|stage| stage.name.stage() != Stage::Change) {
            pages.push(overview_page(given, stage));
            pages.extend(detail_parts(given, stage).iter().map(|part| detail_page(given, stage, &part.key).html));
        }
        pages
    }

    /// サーバーで返す形に仕上げる：ID の説明と、入口への帯を付ける。
    pub fn finished(&self, html: &str) -> String {
        with_top_bar(&self.with_tips(&link_to_combined_sheet(html, &self.bundles())))
    }

    /// 仕様の ID に、その要素の短い説明を付ける。
    pub fn with_tips(&self, html: &str) -> String {
        with_id_tips(self.project.summary(), html)
    }
}

/// 検索の索引（`/search.js`）。pages は、索引に書く場所と、仕上げる前の HTML。
pub fn search_index(pages: &[(String, String)]) -> String {
    let found: Vec<Entry> = pages.iter().flat_map(|(place, html)| entries(place, html)).collect();
    index_js(&found)
}

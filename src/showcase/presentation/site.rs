//! 資料のサーバーの応答：URL を読み、ページ・デモのファイル・音声を返す。

use std::path::Path;
use std::sync::OnceLock;

use super::explain::figure::spoken::figure_voices;
use super::pages::{Page, Pages, error_page, search_index};
use crate::showcase::application::demo_files::demo_file;
use crate::showcase::application::explain::readings;
use crate::showcase::application::figure_audio::{AudioError, FigureAudio};
use crate::showcase::application::viewed_project::{InputsSource, ViewedProject};
use crate::showcase::domain::figure_speech::Reading;
use crate::showcase::domain::page_url::PageUrl;
use crate::showcase::domain::speech::Speech;
use crate::showcase::domain::web::{METHOD_NOT_ALLOWED, NOT_FOUND, OK, Request, Response, UNAVAILABLE};
use crate::specification::application::load::NoSpec;

/// 案件の資料。値は、要求のたびに読み直す。
pub struct Site<'a> {
    pub root: &'a Path,
    pub inputs: InputsSource<'a>,
    pub audio: &'a FigureAudio,
    /// 音声の読み。読みを変えると音声の名前も変わるので、動いている間は、最初に読んだものを使う
    pub readings: OnceLock<Vec<Reading>>,
}

impl Site<'_> {
    pub fn answer(&self, request: &Request) -> Response {
        let response = match request.method.as_str() {
            "GET" | "HEAD" => self.response(&request.target),
            _ => return Response::text(METHOD_NOT_ALLOWED, "GET だけを受け付けます"),
        };
        if request.method == "HEAD" { response.without_body() } else { response }
    }

    fn response(&self, target: &str) -> Response {
        let nothing = || Response::text(NOT_FOUND, "ありません");
        match PageUrl::parse(target) {
            None => nothing(),
            Some(PageUrl::DemoFile(path)) => demo_file(self.root, &path).map_or_else(nothing, |(kind, content)| Response::new(OK, kind, content)),
            Some(PageUrl::Audio(name)) => self.audio_response(&name),
            Some(PageUrl::SearchIndex) => Response::new(OK, "text/javascript; charset=utf-8", self.search_js()),
            Some(url) => self.page(&url),
        }
    }

    fn open(&self) -> Result<ViewedProject, NoSpec> {
        ViewedProject::open(self.root, self.inputs, self.readings.get_or_init(|| readings(self.root)))
    }

    fn page(&self, url: &PageUrl) -> Response {
        let project = match self.open() {
            Ok(project) => project,
            Err(_) if *url == PageUrl::Visual => return Response::html(OK, Pages::visual(self.root)),
            Err(reason) => return Response::html(OK, error_page(&reason.to_string())),
        };
        let pages = Pages { project: &project };
        let page = match url {
            PageUrl::Top => Page::found(pages.top()),
            PageUrl::Stories => Page::found(pages.stories()),
            PageUrl::Story(id) => pages.story(id),
            PageUrl::Demos => Page::found(pages.demos()),
            PageUrl::Index => Page::found(pages.index()),
            PageUrl::Decisions => Page::found(pages.decisions()),
            PageUrl::Sheet(bundle) => pages.sheet(bundle),
            PageUrl::Checks(bundle) => pages.checks(bundle),
            PageUrl::Detail { bundle, part } => pages.detail(bundle, part),
            PageUrl::Overview(bundle) => pages.overview(bundle),
            PageUrl::Raw(bundle) => pages.raw(bundle),
            PageUrl::Adr(id) => Page::found(pages.adr(id)),
            PageUrl::Map => Page::found(pages.map()),
            PageUrl::Visual => Page::found(Pages::visual(self.root)),
            PageUrl::DemoFile(_) | PageUrl::Audio(_) | PageUrl::SearchIndex => return Response::text(NOT_FOUND, "ありません"),
        };
        self.audio.remember(voices(&page.html));
        Response::html(if page.is_found { OK } else { NOT_FOUND }, pages.finished(&page.html))
    }

    /// 検索の索引。仕様を読めなければ、空の索引。
    fn search_js(&self) -> String {
        let all = self.open().map(|project| Pages { project: &project }.all()).unwrap_or_default();
        let from_top = |(url, html): (String, String)| (url.trim_start_matches('/').to_string(), html);
        search_index(&all.into_iter().map(from_top).collect::<Vec<_>>())
    }

    fn audio_response(&self, name: &str) -> Response {
        let (status, reason) = match self.audio.wav(name) {
            Ok(wav) => return Response::new(OK, "audio/wav", wav),
            Err(AudioError::Unknown(reason)) => (NOT_FOUND, reason),
            Err(AudioError::Unavailable(reason)) => (UNAVAILABLE, reason),
        };
        // ブラウザーは音声の失敗の理由を出さないので、端末に出す
        self.audio.say(format!("エラー：音声 {name} を返せません（{status}）：{reason}"));
        Response::text(status, &reason)
    }
}

/// ページの図の読み上げの、音声のファイル名と文。
pub(super) fn voices(html: &str) -> impl Iterator<Item = (String, Speech)> {
    figure_voices(html).into_iter().map(|voice| (voice.path.trim_start_matches("audio/").to_string(), voice.speech))
}

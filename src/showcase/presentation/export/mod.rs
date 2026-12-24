//! 方針 OfflineZip：サーバーで見る資料を、サーバーも VOICEVOX も無しで読める 1 つの zip にする。
//!
//! zip の一番上には、最初に開くファイルだけを置き、ほかは `資料/` に入れる。ファイルの場所は [`links::FileLinks::file_of`] が決める。

pub mod links;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use super::explain::frame::with_notice;
use super::pages::{Pages, search_index};
use super::site::voices;
use crate::foundation::infrastructure::clock;
use crate::showcase::application::audio_folder::{AudioFolder, mp3_name};
use crate::showcase::application::demo_files::all_demo_files;
use crate::showcase::application::exported_audio::{self, ExportedAudio};
use crate::showcase::application::viewed_project::ViewedProject;
use crate::showcase::application::web_server::write_zip;
use crate::showcase::domain::page_url::PageUrl;
use crate::showcase::domain::shown_date::japanese_date;
use crate::showcase::domain::speech::Speech;
use crate::showcase::domain::voice_engine::{EngineRequest, VoiceEnvironment};
use crate::specification::domain::bundle::Stage;
use links::FileLinks;

/// 資料を入れるフォルダー。
const FOLDER: &str = "資料";
const START_FILE: &str = "はじめに開く.html";
const READ_ME: &str = "ひとつ上のフォルダーにある「はじめに開く.html」を、ダブルクリックして開いてください。\r\n最初のページが、ブラウザーに表示されます。\r\n\r\nこのフォルダーのほかのファイルは、最初のページからたどって開けます。直接開く必要はありません。\r\n";
/// 音声を入れないときに、押しても鳴らないボタンと声の名前を隠す。
const HIDE_VOICE: &str = "<style>.ispk,.icredit{display:none!important}</style></head>";

/// 図の読み上げの音声の作り方。
pub struct VoiceOptions<'a> {
    pub request: &'a EngineRequest,
    pub environment: &'a VoiceEnvironment,
}

/// 書き出した結果。
pub struct Exported {
    pub pages: usize,
    /// 作れなかった音声の数
    pub failed_audio: usize,
}

/// zip に入れるファイルの、フォルダーの中のパスと中身。
type Files = Vec<(String, Vec<u8>)>;

/// 資料を zip に書く。voice が None なら、図の読み上げの音声を入れない。デモの音声は入れる。
pub fn export(project: &ViewedProject, voice: Option<&VoiceOptions>, path: &Path, log: &mut dyn Write) -> Result<Exported, String> {
    let pages = Pages { project };
    let links = FileLinks::new(pages.parts());
    let (audio, failed_audio) = match voice {
        Some(options) => figure_audio(&pages, options, log),
        None => {
            let _ = writeln!(log, "図の読み上げの音声は入れません（デモの音声は入れます）");
            Default::default()
        }
    };
    let mut files = page_files(&pages, &links);
    if voice.is_none() {
        each_text(&mut files, |_, html| html.contains("class=\"ispk\"").then(|| html.replacen("</head>", HIDE_VOICE, 1)));
    }
    let count = files.len();
    files.push(("search.js".into(), search_js(&pages, &links).into_bytes()));
    each_text(&mut files, |_, text| {
        let has_audio = !audio.converted.is_empty() && text.contains("audio/");
        has_audio.then(|| audio.converted.iter().fold(text.to_string(), |text, name| text.replace(&format!("audio/{name}"), &format!("audio/{}", mp3_name(name)))))
    });
    // デモの HTML は、sdh demo が作ったまま入れる
    each_text(&mut files, |file, html| (file.ends_with(".html") && !file.starts_with("demo/")).then(|| pages.with_tips(html)));
    files.extend(audio.files.into_iter().map(|(name, content)| (format!("audio/{name}"), content)));

    let mut all: Files = files.into_iter().map(|(file, content)| (format!("{FOLDER}/{file}"), content)).collect();
    all.push((START_FILE.into(), start_page().into_bytes()));
    all.push((format!("{FOLDER}/はじめに.txt"), READ_ME.into()));
    if let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder).map_err(|reason| format!("{} を作れません：{reason}", folder.display()))?;
    }
    write_zip(path, &all).map_err(|reason| format!("{} に書けません：{reason}", path.display()))?;
    Ok(Exported { pages: count, failed_audio })
}

/// 文字のファイルの中身を変える。change が None を返せば、変えない。
fn each_text(files: &mut Files, change: impl Fn(&str, &str) -> Option<String>) {
    for (file, content) in files {
        if let Some(changed) = std::str::from_utf8(content).ok().and_then(|text| change(file, text)) {
            *content = changed.into_bytes();
        }
    }
}

/// 図の読み上げの音声と、作れなかった数。
fn figure_audio(pages: &Pages, options: &VoiceOptions, log: &mut dyn Write) -> (ExportedAudio, usize) {
    let mut wanted: BTreeMap<String, Speech> = BTreeMap::new();
    for html in pages.with_figures() {
        for (name, speech) in voices(&html) {
            wanted.entry(name).or_insert(speech);
        }
    }
    let folder = AudioFolder::of(&pages.project.loaded.root);
    let failed = exported_audio::make_missing(&folder, &wanted, options.request, options.environment, log);
    let audio = exported_audio::collect(&folder, &wanted);
    let as_wav = audio.files.len() - audio.converted.len();
    if !audio.converted.is_empty() {
        let _ = writeln!(log, "音声 {} 件を MP3 にしました", audio.converted.len());
    }
    if as_wav > 0 {
        let _ = writeln!(log, "注意：音声 {as_wav} 件は MP3 にできなかったので、WAV のまま入れます");
    }
    if audio.missing > 0 {
        let _ = writeln!(log, "注意：図の読み上げの音声を {} 件入れられませんでした（その説明は読み上げません）", audio.missing);
    }
    (audio, failed)
}

/// 書き出すページ。リンクを、ファイルの場所へ向けて入れる。
struct PageFiles<'a> {
    links: &'a FileLinks,
    files: Files,
}

impl PageFiles<'_> {
    fn add(&mut self, url: PageUrl, html: &str) {
        if let Some(file) = self.links.file_of(&url) {
            let html = self.links.relinked(html, &file);
            self.files.push((file, html.into_bytes()));
        }
    }
}

/// すべてのページと、デモのファイル。
fn page_files(pages: &Pages, links: &FileLinks) -> Files {
    let root = &pages.project.loaded.root;
    let notice = format!("{} 時点の資料です。", japanese_date(&clock::now_rfc3339()));
    let mut out = PageFiles { links, files: vec![] };
    out.add(PageUrl::Top, &with_notice(&pages.top(), &notice));
    out.add(PageUrl::Index, &with_notice(&pages.index(), &notice));
    out.add(PageUrl::Stories, &pages.stories());
    for story in &pages.project.loaded.spec.stories {
        out.add(PageUrl::Story(story.value.id.clone()), &pages.story(&story.value.id).html);
    }
    out.add(PageUrl::Demos, &pages.demos());
    out.files.extend(all_demo_files(root).into_iter().map(|(path, content)| (format!("demo/{path}"), content)));
    for (name, parts) in pages.parts() {
        let bundle = name.to_string();
        let is_change = name.stage() == Stage::Change;
        if is_change {
            out.add(PageUrl::Sheet(bundle.clone()), &pages.sheet(&bundle).html);
        }
        out.add(PageUrl::Checks(bundle.clone()), &pages.checks(&bundle).html);
        for part in parts {
            let html = pages.detail(&bundle, &part).html;
            out.add(PageUrl::Detail { bundle: bundle.clone(), part }, &html);
        }
        out.add(PageUrl::Raw(bundle.clone()), &pages.raw(&bundle).html);
        if !is_change {
            out.add(PageUrl::Overview(bundle.clone()), &pages.overview(&bundle).html);
        }
    }
    for id in pages.project.adr_ids() {
        let html = pages.adr(&id);
        out.add(PageUrl::Adr(id), &html);
    }
    out.add(PageUrl::Visual, &Pages::visual(root));
    out.add(PageUrl::Map, &pages.map());
    out.add(PageUrl::Decisions, &pages.decisions());
    out.files
}

/// 検索の索引。行き先は、資料のフォルダーからのファイルの場所にする。
fn search_js(pages: &Pages, links: &FileLinks) -> String {
    let to_file = |(url, html): (String, String)| Some((links.file_of(&PageUrl::parse(&url)?)?, html));
    search_index(&pages.all().into_iter().filter_map(to_file).collect::<Vec<_>>())
}

/// zip の一番上に置く、資料の最初のページへ移るページ。
fn start_page() -> String {
    format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta http-equiv=\"refresh\" content=\"0; url={FOLDER}/index.html\"><title>はじめに開く</title></head>\
<body style=\"font:16px/1.8 system-ui,sans-serif;padding:32px\"><p>資料を開いています。開かないときは、<a href=\"{FOLDER}/index.html\">ここを押してください</a>。</p></body></html>\n"
    )
}

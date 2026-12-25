//! sdh demo：台本から HTML と音声を作る。または、台本と HTML と音声が合っているかを確認する。

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use super::{voice, wording};
use crate::foundation::domain::digest::same_text;
use crate::foundation::infrastructure::{files, git};
use crate::showcase::domain::demo_form::form_errors;
use crate::showcase::domain::demo_page::{PageContext, render};
use crate::showcase::domain::demo_place::{
    IGNORE_CONTENT, IGNORE_FILE, SCRIPT_PATTERN, audio_dir, audio_file, audio_link, html_of, same_audio_pattern,
};
use crate::showcase::domain::demo_script::{DemoKind, DemoScript};
use crate::showcase::domain::demo_source::{LoadedScript, embedded_digest, load_script, parse};
use crate::showcase::domain::initial_edition::InitialEdition;
use crate::showcase::domain::speech::Speech;
use crate::showcase::domain::voice_engine::{EngineRequest, ReadyEngine, VoiceEnvironment};
use crate::specification::application::load::LoadedSpec;
use crate::specification::domain::story::Story;

/// 何をするか。
#[derive(Debug, Clone)]
pub struct DemoOptions {
    /// 確認だけを行い、何も書かない
    pub check_only: bool,
    /// ストーリーのデモを初めて書き直したときに、初期版を残すか
    pub keep_initial: bool,
    /// 音声を作るか。確認だけのときは、音声があるかを見るか
    pub with_voice: bool,
    /// VOICEVOX の URL。指定が無ければ空
    pub engine_url: String,
    /// VOICEVOX を起動する実行環境。指定が無ければ空
    pub runtime: String,
    pub wait: Duration,
}

/// 途中で知らせること。起きた順に渡す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DemoNotice {
    /// 台本を読めないか、形が誤っている。HTML は作らない
    InvalidScript(String),
    InitialKept { script: String, initial: String },
    InitialFailed(String),
    /// 言い換えの候補（出力する行の形）。1 件以上ある
    Wording { script: String, lines: Vec<String> },
    /// 確認だけのときの結果
    Checked { script: String, html: String, state: DemoState },
    AudioMade { made: usize, reused: usize, folder: String, credit: String },
    /// 音声 1 つを作れない
    AudioFailed(String),
    /// VOICEVOX を使えない
    NoEngine(String),
    Built { script: String, html: String },
}

/// 台本と、HTML・音声が合っているか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoState {
    UpToDate,
    NoHtml,
    /// HTML が、今の台本から作ったものでない
    Outdated,
    /// HTML は合っているが、音声が足りない。値は足りない件数
    MissingAudio(usize),
}

/// 案件にある台本。パスの順。
pub fn all_scripts(root: &Path) -> Vec<String> {
    files::glob(root, SCRIPT_PATTERN)
}

/// 台本を順に処理する。どれも誤りなく終われば真を返す。HTML を書けないときは、そこで終わって理由を返す。
/// VOICEVOX の起動の状況は log に書く。
pub fn run(
    loaded: &LoadedSpec,
    scripts: Vec<String>,
    options: &DemoOptions,
    environment: &VoiceEnvironment,
    notify: &mut dyn FnMut(DemoNotice),
    log: &mut dyn Write,
) -> Result<bool, String> {
    let mut run = DemoRun { loaded, options, environment, notify, log, engine: None, succeeded: true };
    let mut scripts = scripts;
    let mut next = 0;
    while let Some(path) = scripts.get(next).cloned() {
        next += 1;
        // 初期版を残したら、その HTML も続けて作る
        if let Some(initial) = run.process(&path)?
            && !scripts.contains(&initial)
        {
            scripts.push(initial);
        }
    }
    run.stop_engine();
    Ok(run.succeeded)
}

struct DemoRun<'a> {
    loaded: &'a LoadedSpec,
    options: &'a DemoOptions,
    environment: &'a VoiceEnvironment,
    notify: &'a mut dyn FnMut(DemoNotice),
    log: &'a mut dyn Write,
    /// VOICEVOX。要るときに 1 回だけ探し、使えなかったときも探し直さない
    engine: Option<Result<ReadyEngine, String>>,
    succeeded: bool,
}

impl DemoRun<'_> {
    fn root(&self) -> &Path {
        &self.loaded.root
    }

    fn fail(&mut self, notice: DemoNotice) {
        self.succeeded = false;
        (self.notify)(notice);
    }

    /// 台本 1 つを処理する。初期版を残したら、そのパスを返す。
    fn process(&mut self, path: &str) -> Result<Option<String>, String> {
        let files = self.loaded.files();
        let source = match load_script(&files, path) {
            Ok(source) => source,
            Err(e) => {
                self.fail(DemoNotice::InvalidScript(e));
                return Ok(None);
            }
        };
        let errors = form_errors(&source.script, path, &self.loaded.spec, &files);
        if !errors.is_empty() {
            errors.into_iter().for_each(|e| self.fail(DemoNotice::InvalidScript(format!("{path}：{e}"))));
            return Ok(None);
        }
        let initial = if self.options.check_only { None } else { self.keep_initial(&source) };
        self.suggest_wording(&source);
        if self.options.check_only {
            self.check(&source);
        } else {
            if self.options.with_voice {
                self.make_audio(&source);
            }
            self.build(&source)?;
        }
        Ok(initial)
    }

    fn keep_initial(&mut self, source: &LoadedScript) -> Option<String> {
        if !self.options.keep_initial || source.script.kind() != DemoKind::Story {
            return None;
        }
        match save_initial(self.root(), source) {
            Ok(initial) => {
                let initial = initial?;
                (self.notify)(DemoNotice::InitialKept { script: source.path.clone(), initial: initial.clone() });
                Some(initial)
            }
            Err(e) => {
                self.fail(DemoNotice::InitialFailed(e));
                None
            }
        }
    }

    /// 言い換えの候補を知らせる。初期版は書き直さないので調べない。案件の辞書を読めないときは、何も知らせない。
    fn suggest_wording(&mut self, source: &LoadedScript) {
        if source.script.kind() == DemoKind::InitialStory {
            return;
        }
        let Ok(dictionary) = wording::load_dictionary(self.root()) else { return };
        let lines = wording::suggestion_lines(&dictionary, &source.path, &String::from_utf8_lossy(&source.content));
        if !lines.is_empty() {
            (self.notify)(DemoNotice::Wording { script: source.path.clone(), lines });
        }
    }

    fn check(&mut self, source: &LoadedScript) {
        let state = demo_state(self.root(), source, self.options.with_voice);
        let notice = DemoNotice::Checked { script: source.path.clone(), html: html_of(&source.path), state };
        if state == DemoState::UpToDate { (self.notify)(notice) } else { self.fail(notice) }
    }

    /// 足りない音声を作り、台本から無くなった文の音声を消す。
    fn make_audio(&mut self, source: &LoadedScript) {
        let root = self.root().to_path_buf();
        let _ = files::write_if_missing(&files::join(&root, IGNORE_FILE), IGNORE_CONTENT);
        if !missing_audio(&root, source).is_empty() {
            match self.connect() {
                Ok(engine) => self.add_missing_audio(source, &engine),
                Err(e) => self.fail(DemoNotice::NoEngine(e)),
            }
        }
        let used: BTreeSet<String> = audio_files(source).into_iter().map(|(file, _)| file).collect();
        let made = files::glob(&root, &format!("{}/*.mp3", audio_dir(&source.path)));
        for unused in made.iter().filter(|file| !used.contains(*file)) {
            let _ = std::fs::remove_file(files::join(&root, unused));
        }
    }

    fn connect(&mut self) -> Result<ReadyEngine, String> {
        let (options, environment, log) = (self.options, self.environment, &mut *self.log);
        let connect = || {
            let request = EngineRequest::new(&options.engine_url, &options.runtime, options.wait)?;
            voice::connect(&request, environment, log)
        };
        self.engine.get_or_insert_with(connect).clone()
    }

    fn add_missing_audio(&mut self, source: &LoadedScript, engine: &ReadyEngine) {
        let root = self.root().to_path_buf();
        let (mut made, mut reused) = (0, 0);
        for (file, speech) in audio_files(source) {
            let place = files::join(&root, &file);
            if place.exists() {
                continue;
            }
            // 製品のデモは、ストーリーのデモと同じセリフが多いので、同じ音声があればコピーする
            if copy_same_audio(&root, &file) {
                reused += 1;
                continue;
            }
            let written = voice::synthesize_mp3(&engine.url, &speech)
                .and_then(|mp3| files::replace(&place, "mp3.part", mp3).map_err(|e| format!("{} に書けません：{e}", place.display())));
            match written {
                Ok(()) => made += 1,
                Err(e) => self.fail(DemoNotice::AudioFailed(e)),
            }
        }
        let credit = source.script.effective_voice().credit;
        (self.notify)(DemoNotice::AudioMade { made, reused, folder: audio_dir(&source.path), credit });
    }

    fn build(&mut self, source: &LoadedScript) -> Result<(), String> {
        let root = self.root();
        let story_titles = story_titles(self.loaded);
        let link = |speech: &Speech| {
            let exists = files::join(root, &audio_file(&source.path, speech)).exists();
            exists.then(|| audio_link(&source.path, speech))
        };
        let page = render(&source.script, &PageContext { digest: &source.digest, story_titles: &story_titles, audio_link: &link });
        let html = html_of(&source.path);
        // ここで終わると、起動した VOICEVOX を停止しない。0.9.19 と同じ動き
        std::fs::write(files::join(root, &html), page).map_err(|e| format!("{html} を書けません: {e}"))?;
        (self.notify)(DemoNotice::Built { script: source.path.clone(), html });
        Ok(())
    }

    /// sdh が起動した VOICEVOX だけを停止する。
    fn stop_engine(&self) {
        if let Some(Ok(ReadyEngine { started: Some(started), .. })) = &self.engine {
            voice::stop(started, self.environment);
        }
    }
}

/// ストーリーの ID と題。題が無ければ、したいことを使う。
fn story_titles(loaded: &LoadedSpec) -> BTreeMap<String, String> {
    let title = |story: &Story| if story.title.is_empty() { story.want.clone() } else { story.title.clone() };
    loaded.spec.stories.iter().map(|story| (story.value.id.clone(), title(&story.value))).collect()
}

/// 台本のセリフの順の、音声のファイルと文。同じ文は重なる。
fn audio_files(source: &LoadedScript) -> Vec<(String, Speech)> {
    source.script.speeches().into_iter().map(|speech| (audio_file(&source.path, &speech), speech)).collect()
}

/// まだ無い音声のファイル。
fn missing_audio(root: &Path, source: &LoadedScript) -> BTreeSet<String> {
    audio_files(source).into_iter().map(|(file, _)| file).filter(|file| !files::join(root, file).exists()).collect()
}

/// 台本と、HTML・音声が合っているかを調べる。with_voice が偽なら、音声は見ない。
pub fn demo_state(root: &Path, source: &LoadedScript, with_voice: bool) -> DemoState {
    let Ok(html) = std::fs::read_to_string(files::join(root, &html_of(&source.path))) else { return DemoState::NoHtml };
    if embedded_digest(&html) != Some(&source.digest) {
        return DemoState::Outdated;
    }
    match missing_audio(root, source).len() {
        count if with_voice && count > 0 => DemoState::MissingAudio(count),
        _ => DemoState::UpToDate,
    }
}

/// ほかのデモに同じ名前の音声があれば、コピーする。コピーしたら真。
fn copy_same_audio(root: &Path, file: &str) -> bool {
    let Some(same) = files::glob(root, &same_audio_pattern(file)).into_iter().find(|found| found != file) else { return false };
    let to = files::join(root, file);
    to.parent().is_some_and(|folder| std::fs::create_dir_all(folder).is_ok()) && std::fs::copy(files::join(root, &same), to).is_ok()
}

/// ストーリーのデモを初めて書き直したときに、最後のコミットの台本を初期版として残し、そのパスを返す（INV-0803-KEEP-INITIAL）。
/// 初期版がもうあるか、コミットした台本が無いか、改行のほかに違いが無ければ、何もしない。
fn save_initial(root: &Path, source: &LoadedScript) -> Result<Option<String>, String> {
    let (path, story) = (source.path.as_str(), source.script.story.as_str());
    let initial_path = InitialEdition::path(story);
    if files::join(root, &initial_path).exists() {
        return Ok(None);
    }
    let Some(committed) = committed(root, path) else { return Ok(None) };
    if same_text(&committed, &source.content) {
        return Ok(None);
    }
    let committed = String::from_utf8(committed).map_err(|_| format!("HEAD の {path} が UTF-8 ではありません"))?;
    let script: DemoScript = parse(path, committed.as_bytes()).map_err(|e| format!("HEAD の {e}"))?;
    let Some(initial) = InitialEdition::of(path, committed, &script, story) else { return Ok(None) };
    for image in &initial.images {
        let original = &image.original;
        // 作業ツリーの画像は、もう書き換えられているかもしれないので、コミットに無いときだけ使う
        let content = self::committed(root, original)
            .or_else(|| std::fs::read(files::join(root, original)).ok())
            .ok_or_else(|| format!("初期版の画像 {original} が HEAD にも作業ツリーにもありません"))?;
        let copy = files::join(root, &image.copy);
        files::write(&copy, content).map_err(|e| format!("{} に書けません: {e}", copy.display()))?;
    }
    let content = initial.content(git::first_commit_date(root, path).as_deref());
    std::fs::write(files::join(root, &initial_path), content).map_err(|e| format!("{initial_path} を書けません: {e}"))?;
    Ok(Some(initial_path))
}

/// 最後のコミットの、ファイルの内容。無いか、git を使えなければ None。
pub fn committed(root: &Path, path: &str) -> Option<Vec<u8>> {
    git::file_at(root, "HEAD", path).ok().flatten()
}

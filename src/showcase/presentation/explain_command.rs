//! sdh explain：確認の資料を、ブラウザーで見せる（既定）か、zip に書き出す（--export）。

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc::channel;
use std::time::Duration;

use super::export::{VoiceOptions, export};
use super::pages::Pages;
use super::site::{Site, voices};
use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, ROOT_HELP};
use crate::foundation::domain::args::{CommandOptions, ParsedArgs};
use crate::foundation::infrastructure::files::{join, write_if_missing};
use crate::showcase::application::explain::readings;
use crate::showcase::application::figure_audio::FigureAudio;
use crate::showcase::application::viewed_project::{InputsSource, ViewedProject};
use crate::showcase::application::voice;
use crate::showcase::application::web_server::{WebServer, lan_address, open_browser};
use crate::showcase::domain::speech::Speech;
use crate::showcase::domain::voice_engine::{CONTAINER, EngineRequest, VoiceEnvironment};
use crate::specification::domain::record_place::EXPLAIN_DIR;

const USAGE: &str = "使い方: sdh explain（サーバーを起動する）| sdh explain --export | sdh explain --kana | sdh explain --stop";
/// 書き出した zip を git から除外する設定。
const EXPORT_IGNORE: &str = "# sdh explain --export が置く。出力した zip はコミットしない\n*\n";

/// `sdh explain` の入出力。
struct Command<'a> {
    given: &'a ParsedArgs,
    request: EngineRequest,
    environment: &'a VoiceEnvironment,
    inputs: InputsSource<'a>,
    stdout: &'a mut dyn Write,
    stderr: &'a mut dyn Write,
}

/// inputs は、要求ごとに、判定の結果と確認の記録を渡すもの。サーバーは、止められるまで戻らない。
pub fn explain(args: &[String], environment: &VoiceEnvironment, inputs: InputsSource, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let Some(given) = options(environment).parse(args, stderr) else { return EXIT_USAGE };
    if given.is_on("stop") {
        let message = if voice::stop_remaining(given.text("runtime"), environment) {
            format!("停止しました：{CONTAINER}")
        } else {
            format!("sdh コマンドが起動したコンテナ（{CONTAINER}）は動いていません")
        };
        let _ = writeln!(stderr, "{message}");
        return EXIT_OK;
    }
    let wait = Duration::from_secs(given.integer("wait").try_into().unwrap_or(0));
    let request = match EngineRequest::new(given.text("url"), given.text("runtime"), wait) {
        Ok(request) => request,
        Err(reason) => {
            let _ = writeln!(stderr, "{reason}");
            return EXIT_USAGE;
        }
    };
    let root = Path::new(given.text("root"));
    let project = match ViewedProject::open(root, inputs, &readings(root)) {
        Ok(project) => project,
        Err(reason) => {
            let _ = writeln!(stderr, "{reason}。--root でリポジトリの根を指定してください");
            return EXIT_USAGE;
        }
    };
    let mut command = Command { given: &given, request, environment, inputs, stdout, stderr };
    if given.is_on("export") {
        command.export(&project)
    } else if given.is_on("kana") {
        command.kana(&project)
    } else {
        command.serve(root)
    }
}

fn options(environment: &VoiceEnvironment) -> CommandOptions {
    CommandOptions::new("explain")
        .text("root", ".", ROOT_HELP)
        .integer("port", 8765, "待ち受けるポート（使われていれば、次の番号を順に 10 個まで試す）")
        .switch("no-open", "ブラウザーを開かない")
        .text("url", &environment.url, "VOICEVOX ENGINE の URL（環境変数 VOICEVOX_URL でも指定できる）。既定は、この PC（http://127.0.0.1:50021）と、開発コンテナの中からホストを指す名前（host.containers.internal・host.docker.internal）を探す")
        .text("runtime", "", "VOICEVOX を起動するコンテナの実行環境（docker・podman・nerdctl）。既定は、動いているものを順に探す")
        .integer("wait", 180, "VOICEVOX の起動を待つ秒数（イメージの取得の時間は含まない）")
        .switch("kana", "図の読み上げの読み（カナ）を出す。読み違いを探す（VOICEVOX を使う）")
        .switch("stop", "sdh コマンドが起動した VOICEVOX（コンテナ、またはこの PC に入れたもの）を停止する")
        .switch("export", "要望・要判断事項の一覧・設計資料・デモを、音声ごと 1 つの zip に出力する（持ち出して、サーバー無しで読める）")
        .switch("no-voice", "--export で、図の読み上げの音声を作らず、入れない（デモの音声は入れる）")
        .text("out", "", "--export で出力する zip（既定は .sdh/explain/export/sdh-explain.zip）")
}

impl Command<'_> {
    fn error(&mut self, code: i32, message: &str) -> i32 {
        let _ = writeln!(self.stderr, "{message}");
        code
    }

    /// 資料を zip に書き出す。
    fn export(&mut self, project: &ViewedProject) -> i32 {
        if !self.given.positional().is_empty() {
            return self.error(EXIT_USAGE, &format!("{USAGE}（--export は、全部の工程成果物を出力するので、工程成果物を指定しません）"));
        }
        let path = match self.given.text("out") {
            "" => default_export_path(&project.loaded.root),
            path => PathBuf::from(path),
        };
        let voice = VoiceOptions { request: &self.request, environment: self.environment };
        let voice = (!self.given.is_on("no-voice")).then_some(&voice);
        let exported = match export(project, voice, &path, self.stderr) {
            Ok(exported) => exported,
            Err(reason) => return self.error(EXIT_FAIL, &format!("エラー：{reason}")),
        };
        let _ = writeln!(
            self.stdout,
            "出力しました：{}（ページ {}。展開して「はじめに開く.html」を開くと、サーバー無しで読めます）",
            path.display(),
            exported.pages
        );
        match exported.failed_audio {
            0 => EXIT_OK,
            failed => self.error(EXIT_FAIL, &format!("エラー：音声を {failed} 件作れませんでした（その図の説明は、読み上げずに文字だけで出します）")),
        }
    }

    /// サーバーを起動する。
    fn serve(&mut self, root: &Path) -> i32 {
        if !self.given.positional().is_empty() {
            return self.error(EXIT_USAGE, &format!("{USAGE}（工程成果物は、ブラウザーの一覧から選びます）"));
        }
        let port = u16::try_from(self.given.integer("port").clamp(1, u16::MAX.into())).unwrap_or(u16::MAX);
        let server = match WebServer::listen(port) {
            Ok(server) => server,
            Err(reason) => return self.error(EXIT_USAGE, &format!("待ち受けられません（{port} から 10 個）：{reason}")),
        };
        let page = format!("http://127.0.0.1:{}/", server.port);
        let address = lan_address().unwrap_or_else(|| "<この PC のアドレス>".into());
        let _ = writeln!(self.stdout, "{page} を開いてください（停止するときは Ctrl+C。起動した VOICEVOX は、音声を作り終えたら停止します。音声を作っている途中で停止して VOICEVOX が残ったときは sdh explain --stop）");
        let _ = writeln!(self.stdout, "LAN 内のほかの PC からは http://{address}:{}/ で見られます（内容は認証なしで見えます）", server.port);
        let _ = self.stdout.flush();
        if !self.given.is_on("no-open") {
            open_browser(&page);
        }
        let (log, lines) = channel();
        let audio = FigureAudio::new(root, self.request.clone(), self.environment.clone(), log);
        let site = Site { root, inputs: self.inputs, audio: &audio, readings: OnceLock::new() };
        server.run(&audio, &lines, self.stderr, &|request| site.answer(request));
        EXIT_OK
    }

    /// 図の読み上げの読み（カナ）を出す。
    fn kana(&mut self, project: &ViewedProject) -> i32 {
        // 前のバージョンの書き方（--kana figures）も受け付ける
        if !matches!(self.given.positional(), []) && self.given.positional() != ["figures"] {
            return self.error(EXIT_USAGE, USAGE);
        }
        let speeches: BTreeMap<String, Speech> = Pages { project }.with_spec_figures().iter().flat_map(|html| voices(html)).collect();
        let ready = match voice::connect(&self.request, self.environment, self.stderr) {
            Ok(ready) => ready,
            Err(reason) => return self.error(EXIT_USAGE, &reason),
        };
        let _ = writeln!(self.stderr, "図の読み上げの文 {} 件の読みを出します（読み違いは .sdh/explain/readings.yaml に `語: 読み` で書く）", speeches.len());
        let mut code = EXIT_OK;
        for speech in speeches.values() {
            match voice::kana(&ready.url, &speech.speaker, &speech.say) {
                Ok(kana) => {
                    let _ = writeln!(self.stdout, "{}\n\t{kana}", speech.say);
                }
                Err(reason) => code = self.error(EXIT_FAIL, &format!("読みを作れません：{}（{reason}）", speech.say)),
            }
        }
        if let Some(started) = ready.started {
            voice::stop(&started, self.environment);
        }
        code
    }
}

/// zip の既定の場所。フォルダーごと、git から除外する。
fn default_export_path(root: &Path) -> PathBuf {
    let folder = join(root, EXPLAIN_DIR).join("export");
    // 除外の設定を置けなくても、zip は書けることがある
    let _ = write_if_missing(&folder.join(".gitignore"), EXPORT_IGNORE);
    folder.join("sdh-explain.zip")
}

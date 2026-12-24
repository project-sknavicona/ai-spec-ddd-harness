//! sdh demo：台本から、ブラウザーで再生できる HTML と、読み上げの音声を作る。

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, ROOT_HELP, given_paths};
use crate::foundation::domain::args::CommandOptions;
use crate::showcase::application::demo::{self, DemoNotice, DemoOptions, DemoState, all_scripts};
use crate::showcase::domain::demo_place::{PRODUCT_SCRIPT, change_script, story_script};
use crate::showcase::domain::voice_engine::VoiceEnvironment;
use crate::specification::application::load::load;

/// 台本ごとに出す、言い換えの候補の数の上限。
const SHOWN_WORDING: usize = 20;

/// environment は [`voice::environment`](crate::showcase::application::voice::environment) で作る。
pub fn demo(args: &[String], environment: &VoiceEnvironment, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let options = CommandOptions::new("demo")
        .text("root", ".", ROOT_HELP)
        .switch("check", "台本の形と、HTML が台本と合っているか、音声がすべてあるかだけを確認する（何も書かない）")
        .switch("no-initial", "ストーリーのデモの、最初の版を残さない（製品の動きは変わらず、台本の文だけを直したとき）")
        .switch("no-voice", "音声を作らない（音声の無いスライドは字幕だけで進む。--check では音声を確認しない）")
        .text("url", &environment.url, "VOICEVOX ENGINE の URL（環境変数 VOICEVOX_URL でも指定できる）。既定は sdh explain と同じに探し、無ければ起動する")
        .text("runtime", "", "VOICEVOX を起動するコンテナの実行環境（docker・podman・nerdctl）")
        .integer("wait", 180, "VOICEVOX の起動を待つ秒数");
    let Some(given) = options.parse(args, stderr) else { return EXIT_USAGE };
    let loaded = match load(Path::new(given.text("root"))) {
        Ok(loaded) => loaded,
        Err(e) => {
            let _ = writeln!(stderr, "{e}。--root でリポジトリの根を指定してください");
            return EXIT_USAGE;
        }
    };
    let named = given_paths(&given);
    let scripts = if named.is_empty() { all_scripts(&loaded.root) } else { named };
    if scripts.is_empty() {
        let (story, change) = (story_script("<STORY>"), change_script("<CHG>"));
        let _ = writeln!(stdout, "デモの台本はまだありません（{PRODUCT_SCRIPT}・{story}・{change}）");
        return EXIT_OK;
    }
    let options = DemoOptions {
        check_only: given.is_on("check"),
        keep_initial: !given.is_on("no-initial"),
        with_voice: !given.is_on("no-voice"),
        engine_url: given.text("url").into(),
        runtime: given.text("runtime").into(),
        wait: Duration::from_secs(given.integer("wait").try_into().unwrap_or(0)),
    };
    let mut notify = |notice| {
        let _ = writeln!(stdout, "{}", notice_text(notice));
    };
    match demo::run(&loaded, scripts, &options, environment, &mut notify, stderr) {
        Ok(true) => EXIT_OK,
        Ok(false) => EXIT_FAIL,
        Err(e) => {
            let _ = writeln!(stderr, "{e}");
            EXIT_USAGE
        }
    }
}

fn notice_text(notice: DemoNotice) -> String {
    match notice {
        DemoNotice::InvalidScript(e) | DemoNotice::AudioFailed(e) => format!("[エラー] {e}"),
        DemoNotice::InitialKept { script, initial } => {
            format!("初期版を残しました：{initial}（{script} の前のバージョン。以後は書き直しません。台本と一緒にコミットしてください）")
        }
        DemoNotice::InitialFailed(e) => format!("[エラー] 初期版を残せません：{e}"),
        DemoNotice::Wording { script, lines } => wording_text(&script, &lines),
        DemoNotice::Checked { script, html, state } => match state {
            DemoState::UpToDate => format!("{script}：問題ありません（{html}）"),
            DemoState::MissingAudio(count) => format!("[音声が無い] {script} の音声が {count} 件ありません（sdh demo {script} で作る）"),
            DemoState::Outdated => format!("[古い] {html} が台本と合っていません（sdh demo {script} で再作成する）"),
            DemoState::NoHtml => format!("[無い] {html} がありません（sdh demo {script} で作る）"),
        },
        DemoNotice::AudioMade { made, reused, folder, credit } => {
            format!("音声を作りました：{made} 件・使い回し {reused} 件（{folder}。声：{credit}）")
        }
        DemoNotice::NoEngine(e) => format!("[エラー] 音声を作れません：{e}（音声の無いセリフは字幕だけで進みます）"),
        DemoNotice::Built { script, html } => format!(
            "作りました：{html}（台本 {script} と一緒にコミットしてください。音声（demo/audio/）はコミットしません。ブラウザーで開けば再生されます）"
        ),
    }
}

fn wording_text(script: &str, lines: &[String]) -> String {
    let mut shown: Vec<String> = lines.iter().take(SHOWN_WORDING).map(|line| format!("[言い換え] {line}")).collect();
    if lines.len() > SHOWN_WORDING {
        shown.push(format!("[言い換え] ほか {} か所（sdh wording {script} で全部見る）", lines.len() - SHOWN_WORDING));
    }
    shown.join("\n")
}

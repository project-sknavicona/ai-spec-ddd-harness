//! 公式の VOICEVOX ENGINE（ビルド済みの実行ファイル）を、この PC に入れて起動・停止する。
//! コンテナの実行環境が使えないときに使う。
//!
//! 入れる場所は `<利用者のデータのフォルダー>/sdh/voicevox/<バージョン>`。一度入れたら、次からは取得しない。
//! 配布物は、GitHub リリースの分割された 7z と、その一覧（`.7z.txt`）。取得には curl を使う。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::progress::{self, WaitError, command};
use crate::showcase::domain::voice_engine::{ENGINE_VERSION, EngineUrl, VoiceEnvironment};

const RELEASES: &str = "https://github.com/VOICEVOX/voicevox_engine/releases/download";
/// 展開まで終わったことを示すファイル。途中で終わったものを使わないために見る。
const INSTALLED_FILE: &str = ".sdh-installed";
/// 起動したプロセスの番号のファイル。別の sdh からも停止できるように残す。
const PID_FILE: &str = "sdh-voicevox.pid";
const LOG_FILE: &str = "sdh-voicevox.log";
/// 実行ファイルを探す、フォルダーの深さの上限。
const PROGRAM_DEPTH: usize = 2;

/// この PC に入れる場所。
pub struct EngineFolder<'a> {
    folder: PathBuf,
    environment: &'a VoiceEnvironment,
}

impl<'a> EngineFolder<'a> {
    /// 利用者のデータのフォルダーが分からなければ None。
    pub fn of(environment: &'a VoiceEnvironment) -> Option<EngineFolder<'a>> {
        let data = environment.data_dir.as_ref()?;
        Some(EngineFolder { folder: data.join("sdh").join("voicevox").join(ENGINE_VERSION), environment })
    }

    /// 入れて、実行ファイルのパスを返す。もう入っていれば、取得しない。
    pub fn install(&self, log: &mut dyn Write) -> Result<PathBuf, String> {
        let folder = &self.folder;
        if folder.join(INSTALLED_FILE).is_file()
            && let Some(program) = find_program(folder, PROGRAM_DEPTH)
        {
            return Ok(program);
        }
        let platform = platform()?;
        std::fs::create_dir_all(folder).map_err(|e| format!("{} を作れません：{e}", folder.display()))?;
        let _ = writeln!(
            log,
            "VOICEVOX ENGINE {ENGINE_VERSION}（{platform}）をダウンロードして、{} に入れます（初回だけ。約 2 GB あるので、数分から数十分かかります）",
            folder.display()
        );
        let archive_name = format!("voicevox_engine-{platform}-{ENGINE_VERSION}.7z");
        let archive = folder.join(&archive_name);
        let downloaded = self.download_archive(&archive_name, &archive, log)?;
        let _ = writeln!(log, "展開しています（数分から十数分かかります）");
        extract(&archive, folder, log)?;
        for file in downloaded.iter().chain([&archive]) {
            let _ = std::fs::remove_file(file);
        }
        let program = find_program(folder, PROGRAM_DEPTH)
            .ok_or_else(|| format!("展開したものの中に、実行ファイル（run）がありません：{}", folder.display()))?;
        make_executable(&program);
        std::fs::write(folder.join(INSTALLED_FILE), ENGINE_VERSION).map_err(|e| e.to_string())?;
        let _ = writeln!(log, "入れました：{}", program.display());
        Ok(program)
    }

    /// 一覧と分割ファイルを取得し、1 つの 7z につなぐ。取得したファイルを返す。
    fn download_archive(&self, name: &str, archive: &Path, log: &mut dyn Write) -> Result<Vec<PathBuf>, String> {
        let list = self.folder.join(format!("{name}.txt"));
        self.download(&format!("{name}.txt"), &list, log)?;
        let text = std::fs::read_to_string(&list).map_err(|e| e.to_string())?;
        let parts: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
        // 入れる場所の外に書かないよう、ファイルの名前だけを受け付ける
        if parts.is_empty() || parts.iter().any(|part| part.contains(['/', '\\']) || part.contains("..")) {
            return Err(format!("分割ファイルの一覧が読めません：{}", list.display()));
        }
        let mut joined = std::fs::File::create(archive).map_err(|e| format!("{} を作れません：{e}", archive.display()))?;
        let mut downloaded = vec![list];
        for part in parts {
            let file = self.folder.join(part);
            // 前の実行で取得し終えた分割ファイルは、取得し直さない
            if !file.is_file() {
                self.download(part, &file, log)?;
            }
            let mut content = std::fs::File::open(&file).map_err(|e| e.to_string())?;
            std::io::copy(&mut content, &mut joined).map_err(|e| format!("{} を連結できません：{e}", archive.display()))?;
            downloaded.push(file);
        }
        Ok(downloaded)
    }

    /// リリースのファイル 1 つを取得する。途中のものを to に残さない。
    fn download(&self, name: &str, to: &Path, log: &mut dyn Write) -> Result<(), String> {
        let url = format!("{RELEASES}/{ENGINE_VERSION}/{name}");
        let part = to.with_extension("part");
        let mut report = |elapsed: Duration| {
            let megabytes = std::fs::metadata(&part).map_or(0, |m| m.len() / 1_000_000);
            let _ = writeln!(log, "ダウンロードしています：{megabytes} MB（{} 秒）", elapsed.as_secs());
        };
        let mut curl = command("curl", self.environment.command_path.as_ref());
        curl.args(["-fSL", "--retry", "3", "-o"]).arg(&part).arg(&url);
        let done = progress::run(&mut curl, None, &mut report).map_err(|e| match e {
            WaitError::NotStarted(e) => format!("curl を実行できません（VOICEVOX のダウンロードに使う）：{e}"),
            WaitError::Unknown(e) => format!("curl を待てません：{e}"),
            WaitError::TimedOut => "curl を待てません".into(),
        })?;
        if !done.success {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{url} を取得できません：{}", done.stderr.lines().last().unwrap_or_default()));
        }
        std::fs::rename(&part, to).map_err(|e| format!("{} に置けません：{e}", to.display()))
    }

    /// 入れた VOICEVOX ENGINE を、この PC からだけ接続できるように起動する。応答は待たない。
    pub fn start(&self, program: &Path, url: &EngineUrl) -> Result<(), String> {
        let folder = program.parent().ok_or("実行ファイルの場所が分かりません")?;
        let output = std::fs::File::create(folder.join(LOG_FILE)).map_err(|e| e.to_string())?;
        let child = Command::new(program)
            .args(["--host", "127.0.0.1", "--port", &url.port.to_string()])
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(output.try_clone().map_err(|e| e.to_string())?)
            .stderr(output)
            .spawn()
            .map_err(|e| format!("{} を動かせません：{e}", program.display()))?;
        let _ = std::fs::write(self.folder.join(PID_FILE), child.id().to_string());
        Ok(())
    }

    /// sdh が起動したプロセスを停止する。番号のファイルが無ければ何もしない。停止したら真。
    /// 番号がほかのプロセスに使われた後に停止しないよう、ファイルは 1 回で消す。
    pub fn stop(&self) -> bool {
        let file = self.folder.join(PID_FILE);
        let Ok(pid) = std::fs::read_to_string(&file) else { return false };
        let _ = std::fs::remove_file(&file);
        // 0 と負の数は、プロセスの集まりを指すので使わない
        pid.trim().parse().is_ok_and(|pid: i32| pid > 0 && terminate(pid))
    }
}

/// 配布物の名前に入っている、OS と CPU の組み合わせ。
fn platform() -> Result<&'static str, String> {
    let (os, cpu) = (std::env::consts::OS, std::env::consts::ARCH);
    match (os, cpu) {
        ("linux", "x86_64") => Ok("linux-cpu-x64"),
        ("linux", "aarch64") => Ok("linux-cpu-arm64"),
        ("macos", "x86_64") => Ok("macos-x64"),
        ("macos", "aarch64") => Ok("macos-arm64"),
        // ARM64 の Windows でも、x86_64 用が動く
        ("windows", _) => Ok("windows-cpu"),
        _ => Err(format!("この OS・CPU（{os} {cpu}）向けの VOICEVOX ENGINE はありません")),
    }
}

/// 7z を展開する。長くかかるので、別のスレッドで行い、待つ間に途中の状況を出す。
fn extract(archive: &Path, folder: &Path, log: &mut dyn Write) -> Result<(), String> {
    let (from, to) = (archive.to_path_buf(), folder.to_path_buf());
    let job = std::thread::spawn(move || sevenz_rust2::decompress_file(&from, &to).map_err(|e| e.to_string()));
    let mut report = |elapsed: Duration| {
        let _ = writeln!(log, "展開しています（{} 秒）", elapsed.as_secs());
    };
    progress::wait_until(None, &mut report, &mut || job.is_finished());
    let extracted = job.join().map_err(|_| "展開の途中で停止しました".to_string())?;
    extracted.map_err(|e| format!("{} を展開できません：{e}", archive.display()))
}

/// 実行ファイル（run か run.exe）を探す。浅いフォルダーを先に見る。
fn find_program(folder: &Path, depth: usize) -> Option<PathBuf> {
    let program = folder.join(if cfg!(windows) { "run.exe" } else { "run" });
    if program.is_file() {
        return Some(program);
    }
    let below = depth.checked_sub(1)?;
    let children = std::fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path());
    children.filter(|path| path.is_dir()).find_map(|path| find_program(&path, below))
}

#[cfg(unix)]
fn make_executable(program: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755));
}

#[cfg(not(unix))]
fn make_executable(_: &Path) {}

#[cfg(unix)]
fn terminate(pid: i32) -> bool {
    // SAFETY: シグナルを送るだけで、メモリーには触れない
    unsafe { libc::kill(pid, libc::SIGTERM) == 0 }
}

#[cfg(not(unix))]
fn terminate(pid: i32) -> bool {
    let mut command = Command::new("taskkill");
    command.args(["/PID", &pid.to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null());
    command.status().is_ok_and(|status| status.success())
}

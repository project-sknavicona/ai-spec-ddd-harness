//! コンテナで VOICEVOX を起動できないときに、公式の VOICEVOX ENGINE（ビルド済みの実行ファイル）を
//! この PC にダウンロードして、そのまま動かす。
//!
//! - 置き場所は、データのフォルダー（Linux・macOS は `${XDG_DATA_HOME:-~/.local/share}/sdh/voicevox/<版>`、
//!   Windows は `%LOCALAPPDATA%\sdh\voicevox\<版>`）。一度入れたら、次からはダウンロードしない。
//! - 公式のリリース（GitHub の VOICEVOX/voicevox_engine）の 7z を、curl で取得して、sevenz-rust2 で展開する。
//!   7z は分割されていることがあるので、部品の一覧（`.7z.txt`）を読んで、つなげてから展開する。
//! - 動かすのは `run --host 127.0.0.1 --port <ポート>`。動かしたプロセスの番号をファイルに書き、止めるときに使う
//!   （sdh explain --stop のように、別の sdh からも止められるように）。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::Url;

/// 入れる VOICEVOX ENGINE の版（コンテナのイメージと同じ版にそろえる）。
pub const VERSION: &str = "0.26.1";
/// ダウンロードする場所。
const RELEASE: &str = "https://github.com/VOICEVOX/voicevox_engine/releases/download";

/// この PC 向けの 7z の名前の中ほど（CPU 版）。対応していなければ None。
fn target() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux-cpu-x64"),
        ("linux", "aarch64") => Some("linux-cpu-arm64"),
        // Windows の ARM 版は、x64 版を動かす（Windows 11 の互換機能で動く）
        ("windows", _) => Some("windows-cpu"),
        ("macos", "aarch64") => Some("macos-arm64"),
        ("macos", "x86_64") => Some("macos-x64"),
        _ => None,
    }
}

/// 入れる場所。
pub fn dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?
    } else {
        match std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            Some(d) => PathBuf::from(d),
            None => PathBuf::from(std::env::var_os("HOME")?).join(".local").join("share"),
        }
    };
    Some(base.join("sdh").join("voicevox").join(VERSION))
}

/// 展開を終えた印（ダウンロードや展開の途中で止まったものを使わないため）。
const DONE: &str = ".sdh-installed";
/// 動かしたプロセスの番号を書くファイル。
const PID: &str = "sdh-voicevox.pid";

/// 展開したフォルダーの中から、実行ファイル（run・run.exe）を探す（2 段下まで）。
fn find_run(d: &Path) -> Option<PathBuf> {
    find_run_in(d, 2)
}

fn find_run_in(d: &Path, depth: u32) -> Option<PathBuf> {
    let here = d.join(if cfg!(windows) { "run.exe" } else { "run" });
    if here.is_file() {
        return Some(here);
    }
    if depth == 0 {
        return None;
    }
    std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).find_map(|p| find_run_in(&p, depth - 1))
}

/// curl で 1 つのファイルを取得する。長くかかるので、取得した大きさを 30 秒ごとに log に書く。
fn download(url: &str, to: &Path, log: &mut dyn Write) -> Result<(), String> {
    let tmp = to.with_extension("part");
    let mut child = Command::new("curl")
        .args(["-fSL", "--retry", "3", "-o"])
        .arg(&tmp)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl を実行できません（VOICEVOX のダウンロードに使う）：{e}"))?;
    let mut err = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut b = String::new();
        if let Some(e) = err.as_mut() {
            let _ = std::io::Read::read_to_string(e, &mut b);
        }
        b
    });
    let t0 = Instant::now();
    let mut told = Duration::ZERO;
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| format!("curl を待てません：{e}"))? {
            break s;
        }
        let el = t0.elapsed();
        if el >= told + Duration::from_secs(30) {
            told = el;
            let mb = std::fs::metadata(&tmp).map(|m| m.len() / 1_000_000).unwrap_or(0);
            let _ = writeln!(log, "ダウンロードしています：{mb} MB（{} 秒）", el.as_secs());
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    let stderr = reader.join().unwrap_or_default();
    if !status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{url} を取得できません：{}", stderr.trim().lines().last().unwrap_or("")));
    }
    std::fs::rename(&tmp, to).map_err(|e| format!("{} に置けません：{e}", to.display()))
}

/// VOICEVOX ENGINE を入れる（入っていれば何もしない）。返すのは実行ファイルの場所。
pub fn install(log: &mut dyn Write) -> Result<PathBuf, String> {
    let t = target().ok_or_else(|| format!("この OS・CPU（{} {}）向けの VOICEVOX ENGINE はありません", std::env::consts::OS, std::env::consts::ARCH))?;
    let d = dir().ok_or("VOICEVOX を入れる場所（ホームのフォルダー）が分かりません")?;
    if d.join(DONE).is_file()
        && let Some(r) = find_run(&d)
    {
        return Ok(r);
    }
    std::fs::create_dir_all(&d).map_err(|e| format!("{} を作れません：{e}", d.display()))?;
    let name = format!("voicevox_engine-{t}-{VERSION}");
    let _ = writeln!(log, "VOICEVOX ENGINE {VERSION}（{t}）をダウンロードして、{} に入れます（初回だけ。約 2 GB あるので、数分から数十分かかります）", d.display());
    // 部品の一覧（分割されていなければ 1 つ）
    let list = d.join(format!("{name}.7z.txt"));
    download(&format!("{RELEASE}/{VERSION}/{name}.7z.txt"), &list, log)?;
    let parts: Vec<String> = std::fs::read_to_string(&list).map_err(|e| e.to_string())?.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
    if parts.is_empty() || parts.iter().any(|p| p.contains('/') || p.contains('\\') || p.contains("..")) {
        return Err(format!("分割ファイルの一覧が読めません：{}", list.display()));
    }
    let archive = d.join(format!("{name}.7z"));
    {
        let mut out = std::fs::File::create(&archive).map_err(|e| format!("{} を作れません：{e}", archive.display()))?;
        for p in &parts {
            let local = d.join(p);
            if !local.is_file() {
                download(&format!("{RELEASE}/{VERSION}/{p}"), &local, log)?;
            }
            let mut f = std::fs::File::open(&local).map_err(|e| e.to_string())?;
            std::io::copy(&mut f, &mut out).map_err(|e| format!("{} を連結できません：{e}", archive.display()))?;
        }
    }
    let _ = writeln!(log, "展開しています（数分から十数分かかります）");
    // 展開は長くかかるので、別のスレッドで行い、待っている間も 30 秒ごとに途中経過を出す（黙って待たせない）
    let job = {
        let (a, d) = (archive.clone(), d.clone());
        std::thread::spawn(move || sevenz_rust2::decompress_file(&a, &d).map_err(|e| e.to_string()))
    };
    let t0 = Instant::now();
    let mut told = Duration::ZERO;
    while !job.is_finished() {
        std::thread::sleep(Duration::from_millis(500));
        let el = t0.elapsed();
        if el >= told + Duration::from_secs(30) {
            told = el;
            let _ = writeln!(log, "展開しています（{} 秒）", el.as_secs());
        }
    }
    job.join()
        .map_err(|_| "展開の途中で停止しました".to_string())?
        .map_err(|e| format!("{} を展開できません：{e}", archive.display()))?;
    // 取得したもの（展開の元）は消す（展開したものだけ残す）
    let _ = std::fs::remove_file(&archive);
    for p in &parts {
        let _ = std::fs::remove_file(d.join(p));
    }
    let _ = std::fs::remove_file(&list);
    let run = find_run(&d).ok_or_else(|| format!("展開したものの中に、実行ファイル（run）がありません：{}", d.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::write(d.join(DONE), VERSION).map_err(|e| e.to_string())?;
    let _ = writeln!(log, "入れました：{}", run.display());
    Ok(run)
}

/// 入れた VOICEVOX ENGINE を、この PC の 127.0.0.1 だけで動かす（応答は待たない）。出力は、入れた場所の log に書く。
pub fn start(run: &Path, u: &Url) -> Result<(), String> {
    let d = run.parent().ok_or("実行ファイルの場所が分かりません")?;
    let logf = std::fs::File::create(d.join("sdh-voicevox.log")).map_err(|e| e.to_string())?;
    let child = Command::new(run)
        .args(["--host", "127.0.0.1", "--port", &u.port.to_string()])
        .current_dir(d)
        .stdin(Stdio::null())
        .stdout(logf.try_clone().map_err(|e| e.to_string())?)
        .stderr(logf)
        .spawn()
        .map_err(|e| format!("{} を動かせません：{e}", run.display()))?;
    if let Some(base) = dir() {
        let _ = std::fs::write(base.join(PID), child.id().to_string());
    }
    Ok(())
}

/// 動かした VOICEVOX ENGINE を止める（番号のファイルがあるときだけ）。止めたら true。
pub fn stop() -> bool {
    let Some(p) = dir().map(|d| d.join(PID)) else { return false };
    let Ok(pid) = std::fs::read_to_string(&p) else { return false };
    let _ = std::fs::remove_file(&p);
    let Ok(pid) = pid.trim().parse::<u32>() else { return false };
    kill(pid)
}

#[cfg(unix)]
fn kill(pid: u32) -> bool {
    // SAFETY: シグナルを送るだけ。番号が別のプロセスに使い回されている恐れは、番号のファイルを止めるたびに消すことで小さくする
    unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) == 0 }
}

#[cfg(windows)]
fn kill(pid: u32) -> bool {
    Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

//! 長くかかる処理を待つ間、途中の状況を 30 秒ごとに知らせる。

use std::ffi::OsString;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const REPORT_INTERVAL: Duration = Duration::from_secs(30);

/// コマンドを終わりまで待った結果。
pub struct Finished {
    pub success: bool,
    /// 標準エラー。前後の空白は除く
    pub stderr: String,
}

/// コマンドを待てなかった理由。
pub enum WaitError {
    /// プログラムを起動できない
    NotStarted(std::io::Error),
    /// 終わったかを調べられない
    Unknown(std::io::Error),
    /// 時間の上限を過ぎたので、停止した
    TimedOut,
}

/// コマンドを探す PATH を決めて、コマンドを作る。
pub fn command(program: &str, path: Option<&OsString>) -> Command {
    let mut command = Command::new(program);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    command
}

/// コマンドを実行して待つ。limit を過ぎたら停止する。report には、30 秒ごとに経過した時間を渡す。標準出力は捨てる。
pub fn run(command: &mut Command, limit: Option<Duration>, report: &mut dyn FnMut(Duration)) -> Result<Finished, WaitError> {
    let mut child =
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(WaitError::NotStarted)?;
    // 出力がたまって相手の処理が進まなくならないよう、別のスレッドで読み続ける
    let stderr = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut out = vec![];
        if let Some(mut stderr) = stderr {
            let _ = stderr.read_to_end(&mut out);
        }
        out
    });
    let mut status = None;
    let finished = wait_until(limit, report, &mut || match child.try_wait() {
        Ok(None) => false,
        done => {
            status = Some(done);
            true
        }
    });
    if !finished {
        let _ = child.kill();
        let _ = child.wait();
        return Err(WaitError::TimedOut);
    }
    let success = match status {
        Some(Err(e)) => return Err(WaitError::Unknown(e)),
        Some(Ok(status)) => status.is_some_and(|s| s.success()),
        None => false,
    };
    let stderr = String::from_utf8_lossy(&reader.join().unwrap_or_default()).trim().to_string();
    Ok(Finished { success, stderr })
}

/// is_done が真になるまで待つ。limit を過ぎたら偽を返す。
pub fn wait_until(limit: Option<Duration>, report: &mut dyn FnMut(Duration), is_done: &mut dyn FnMut() -> bool) -> bool {
    let start = Instant::now();
    let mut next_report = REPORT_INTERVAL;
    loop {
        if is_done() {
            return true;
        }
        let elapsed = start.elapsed();
        if limit.is_some_and(|limit| elapsed >= limit) {
            return false;
        }
        if elapsed >= next_report {
            next_report = elapsed + REPORT_INTERVAL;
            report(elapsed);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

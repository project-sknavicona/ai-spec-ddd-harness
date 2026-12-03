//! sdh：仕様駆動＋ドメイン駆動のハーネスの検査を行う sdh コマンド。
//! 判定・要チェック項目・本文は、入力だけで決まる（例外は sdh explain の音声。cli を見る）。

use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    let stdin = std::io::stdin();
    let mut out = stdout.lock();
    let mut err = stderr.lock();
    let mut inp = stdin.lock();
    let code = sdh::cli::run(
        &args,
        &mut sdh::cli::Io { stdout: &mut out, stderr: &mut err, stdin: &mut inp, check_human: &sdh::signoff::check_human },
    );
    let _ = out.flush();
    std::process::exit(code);
}

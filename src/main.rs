//! sdh：仕様駆動＋ドメイン駆動のハーネスの検査の道具。
//! ネットワークに出ず、AI を呼ばず、同じ入力なら同じ結果を返す。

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

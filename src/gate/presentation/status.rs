//! sdh status：工程のどこにいるか、審査・承認の状態、次にすることを出す。判定はしない。

use std::io::Write;
use std::path::Path;

use super::status_text::status_text;
use super::{EXIT_OK, EXIT_USAGE};
use crate::foundation::domain::args::CommandOptions;
use crate::gate::application::status_reads::StatusReads;
use crate::specification::application::load::load;

/// 失効や指摘があっても、終了コードは 0 にする。
pub fn status(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let Some(given) = CommandOptions::new("status").text("root", ".", "リポジトリの根").parse(args, stderr) else { return EXIT_USAGE };
    match load(Path::new(given.text("root"))) {
        Ok(loaded) => {
            let _ = stdout.write_all(status_text(&StatusReads::new(&loaded)).as_bytes());
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(stderr, "{e}。--root でリポジトリの根を指定してください");
            EXIT_USAGE
        }
    }
}

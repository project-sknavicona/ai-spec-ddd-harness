//! sdh migrate：spec/ の YAML を、この sdh が読める形式の版に移す。

use std::io::Write;
use std::path::Path;

use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, ROOT_HELP};
use crate::foundation::domain::args::CommandOptions;
use crate::specification::application::migrate::migrate_all;
use crate::specification::domain::migration::Migration;

/// tool_version は、実行している sdh のバージョン。
pub fn migrate(args: &[String], tool_version: &str, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let options = CommandOptions::new("migrate").text("root", ".", ROOT_HELP).switch("dry-run", "書き換えずに、移すファイルを示すだけ");
    let Some(given) = options.parse(args, stderr) else { return EXIT_USAGE };
    let dry_run = given.is_on("dry-run");
    let (mut moved, mut left, mut failed) = (0, 0, None);
    let result = migrate_all(Path::new(given.text("root")), dry_run, &mut |path, migration| {
        let line = match migration {
            Migration::Current => return true,
            Migration::Newer { format } => {
                left += 1;
                format!("形式 {format} は、このバージョンの sdh コマンド（{tool_version}）より新しいバージョンです。sdh コマンドを新しくしてください")
            }
            Migration::NoStep { format } => {
                left += 1;
                format!("形式 {format} を移す手順がありません")
            }
            Migration::Moved { .. } => {
                moved += 1;
                if dry_run { "移します".into() } else { "移しました".into() }
            }
            Migration::Failed(reason) => {
                failed = Some(format!("{path}：移せません: {reason}"));
                return false;
            }
        };
        let _ = writeln!(stdout, "{path}：{line}");
        true
    });
    if let Err(e) = result {
        let _ = writeln!(stderr, "{e}");
        return EXIT_USAGE;
    }
    if let Some(failure) = failed {
        let _ = writeln!(stderr, "{failure}");
        return EXIT_FAIL;
    }
    if moved == 0 && left == 0 {
        let _ = writeln!(stdout, "移すファイルはありません（すべて今の形式のバージョンです）");
    }
    if left > 0 { EXIT_FAIL } else { EXIT_OK }
}

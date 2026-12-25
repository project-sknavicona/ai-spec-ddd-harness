//! sdh recheck：CI で、受領証のテストの一部を再実行して照合する。

use std::io::Write;
use std::path::Path;

use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, ROOT_HELP};
use crate::attestation::application::recheck::{self, Recheck};
use crate::attestation::domain::rerun_filter::Mismatch;
use crate::foundation::domain::args::CommandOptions;

pub fn recheck(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let options = CommandOptions::new("recheck").text("root", ".", ROOT_HELP).integer("n", 10, "再実行するテストの数");
    let Some(given) = options.parse(args, stderr) else { return EXIT_USAGE };
    let count = usize::try_from(given.integer("n")).unwrap_or(0);
    let result = recheck::recheck(Path::new(given.text("root")), count, &mut |bytes| {
        let _ = stderr.write_all(bytes);
    });
    let message = match result {
        Recheck::NoReceipt(reason) => {
            let _ = writeln!(stderr, "{reason}");
            return EXIT_FAIL;
        }
        Recheck::Same { commit, total, rerun } => {
            let _ = writeln!(stdout, "受領証（{commit}）のテスト {total} 件のうち {rerun} 件を再実行し、結果が一致しました");
            return EXIT_OK;
        }
        Recheck::Dirty => "受領証は、コミットしていない変更がある状態で作られています。照合に使えません".to_string(),
        Recheck::NoTests => "受領証に、再実行できるテストの結果がありません".to_string(),
        Recheck::OtherCommand(command) => format!(
            "受領証のコマンド（{}）は go test・cargo test ではないので、再実行できません（再実行できるのは go test と cargo test だけ）",
            command.join(" ")
        ),
        Recheck::Different(mismatches) => {
            format!("受領証と再実行の結果が合いません：{}", mismatches.iter().map(shown).collect::<Vec<_>>().join("、"))
        }
    };
    let _ = writeln!(stdout, "{message}");
    EXIT_FAIL
}

fn shown(mismatch: &Mismatch) -> String {
    let rerun = mismatch.rerun.as_ref().map_or("結果なし", |outcome| outcome.name());
    format!("{}（受領証：{}、再実行：{rerun}）", mismatch.test, mismatch.receipt.name())
}

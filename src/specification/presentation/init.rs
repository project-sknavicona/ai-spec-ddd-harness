//! sdh init：新しい案件の仕様を作る。

use std::io::Write;
use std::path::Path;

use super::{EXIT_OK, EXIT_USAGE, ROOT_HELP};
use crate::foundation::domain::args::CommandOptions;
use crate::specification::application::create;

pub fn init(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let options = CommandOptions::new("init").text("root", ".", ROOT_HELP);
    let Some(given) = options.parse(args, stderr) else { return EXIT_USAGE };
    let created = create::init(Path::new(given.text("root")), &mut |path| {
        let _ = writeln!(stdout, "作りました：{path}");
    });
    match created {
        Ok(()) => EXIT_OK,
        Err(e) => {
            let _ = writeln!(stderr, "{e}");
            EXIT_USAGE
        }
    }
}

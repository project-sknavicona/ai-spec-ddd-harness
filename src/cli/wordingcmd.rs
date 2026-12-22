//! sdh wording：無理に和語にした言い方（技術用語として一般的な表記があるもの）を、言い換えの辞書で探す。

use super::{EXIT_OK, EXIT_USAGE, Io, report_err, root_of};
use crate::util::join;
use crate::wording::{PROJECT_FILE, default_targets, lines, load, scan};

pub fn cmd_wording(args: &[String], io: &mut Io) -> i32 {
    let mut fs = super::flags::Flags::new("wording");
    fs.string("root", ".", "リポジトリの根").bool("list", "辞書の一覧を出す（探さない）");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let d = match load(&root) {
        Ok(d) => d,
        Err(e) => return report_err(io.stderr, &e),
    };
    if fs.flag("list") {
        for w in &d.words {
            let _ = writeln!(io.stdout, "{} → {}{}", w.avoid.join("・"), w.r#use, if w.note.is_empty() { String::new() } else { format!("（{}）", w.note) });
        }
        return EXIT_OK;
    }
    let mut targets: Vec<String> = fs.args().iter().map(|a| a.trim_start_matches("./").replace('\\', "/")).collect();
    if targets.is_empty() {
        targets = default_targets(&root);
    }
    let mut total = 0;
    for rel in &targets {
        let Ok(text) = std::fs::read_to_string(join(&root, rel)) else { continue };
        let hits = scan(&d, &text);
        total += hits.len();
        for l in lines(rel, &hits) {
            let _ = writeln!(io.stdout, "{l}");
        }
    }
    let _ = writeln!(
        io.stdout,
        "{}",
        if total == 0 { "無理に和語にした言い方は見つかりませんでした".to_string() } else { format!("言い換えの候補：{total} か所（文脈に合わせて直す。正しい使い方なら {PROJECT_FILE} の allow に書く）") }
    );
    EXIT_OK
}

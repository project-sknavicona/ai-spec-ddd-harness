//! sdh wording：無理に和語にした言い方（技術用語として一般的な表記があるもの）を、言い換えの辞書で探す。

use super::{EXIT_OK, EXIT_USAGE, Io, report_err, root_of};
use crate::util::join;
use crate::wording::{PROJECT_FILE, code_strings, code_targets, default_targets, is_code, lines, load, scan};

pub fn cmd_wording(args: &[String], io: &mut Io) -> i32 {
    let mut fs = super::flags::Flags::new("wording");
    fs.string("root", ".", "リポジトリの根")
        .bool("list", "辞書の一覧を出す（探さない）")
        .bool("code", "製品のコードの文字列（画面・端末・通知に出る文）だけを探す（テスト・コメントは見ない）")
        .bool("docs", "人が読む資料（ストーリー・仕様・デモと解説の台本）だけを探す");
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
    let given = !targets.is_empty();
    let mut unread = false;
    if targets.is_empty() {
        let (code, docs) = (fs.flag("code"), fs.flag("docs"));
        if docs || !code {
            targets.extend(default_targets(&root));
        }
        if code || !docs {
            targets.extend(code_targets(&root));
        }
    }
    let mut total = 0;
    for rel in &targets {
        // 引数で渡されたファイルが読めないときは、「見つかりませんでした」と言わずに、読めないと伝える
        let abs = if std::path::Path::new(rel).is_absolute() { std::path::PathBuf::from(rel) } else { join(&root, rel) };
        let text = match std::fs::read_to_string(&abs) {
            Ok(t) => t,
            Err(e) => {
                if given {
                    let _ = writeln!(io.stderr, "{rel} を読めません：{e}（UTF-8 のファイルを、リポジトリの根からのパスか絶対パスで指定してください）");
                    unread = true;
                }
                continue;
            }
        };
        let hits = if is_code(rel) { scan(&d, &code_strings(rel, &text)) } else { scan(&d, &text) };
        total += hits.len();
        for l in lines(rel, &hits) {
            let _ = writeln!(io.stdout, "{l}");
        }
    }
    if unread {
        return EXIT_USAGE;
    }
    let _ = writeln!(
        io.stdout,
        "{}",
        if total == 0 { "無理に和語にした言い方は見つかりませんでした".to_string() } else { format!("言い換えの候補：{total} か所（文脈に合わせて直す。正しい使い方なら {PROJECT_FILE} の allow に書く）") }
    );
    EXIT_OK
}

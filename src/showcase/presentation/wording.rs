//! sdh wording：使わない言い方と、言い換えの候補を出す。

use std::io::Write;
use std::path::Path;

use super::{EXIT_OK, EXIT_USAGE, ROOT_HELP, given_paths};
use crate::foundation::domain::args::{CommandOptions, ParsedArgs};
use crate::showcase::application::wording::{code_files, documents, load_dictionary, suggestions_in};
use crate::showcase::domain::wording_dictionary::PROJECT_DICTIONARY;

/// 候補が見つかっても、終了コードは 0 にする（INV-0805-SUGGEST-ONLY）。
pub fn wording(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let options = CommandOptions::new("wording")
        .text("root", ".", ROOT_HELP)
        .switch("list", "辞書の一覧を出す（探さない）")
        .switch("code", "製品のコードの文字列（画面・端末・通知に出る文）だけを探す（テスト・コメントは見ない）")
        .switch("docs", "人が読む資料（ストーリー・仕様・デモの台本）だけを探す");
    let Some(given) = options.parse(args, stderr) else { return EXIT_USAGE };
    let root = Path::new(given.text("root"));
    let dictionary = match load_dictionary(root) {
        Ok(dictionary) => dictionary,
        Err(e) => {
            let _ = writeln!(stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    if given.is_on("list") {
        for group in &dictionary.words {
            let _ = writeln!(stdout, "{}", group.to_line());
        }
        return EXIT_OK;
    }
    let named = given_paths(&given);
    let is_named = !named.is_empty();
    let targets = if is_named { named } else { default_targets(root, &given) };
    let (mut count, mut has_unreadable) = (0, false);
    for path in &targets {
        match suggestions_in(root, path, &dictionary) {
            Ok(lines) => {
                count += lines.len();
                lines.iter().for_each(|line| drop(writeln!(stdout, "{line}")));
            }
            // 人が指定していないファイルを読めないときは、何も出さずに飛ばす
            Err(_) if !is_named => {}
            Err(e) => {
                let hint = "UTF-8 のファイルを、リポジトリの根からのパスか絶対パスで指定してください";
                let _ = writeln!(stderr, "{path} を読めません：{e}（{hint}）");
                has_unreadable = true;
            }
        }
    }
    if has_unreadable {
        return EXIT_USAGE;
    }
    let _ = match count {
        0 => writeln!(stdout, "無理に和語にした言い方は見つかりませんでした"),
        _ => writeln!(
            stdout,
            "言い換えの候補：{count} か所（文脈に合わせて直す。正しい使い方なら {PROJECT_DICTIONARY} の allow に書く）"
        ),
    };
    EXIT_OK
}

/// `--docs` なら資料、`--code` ならコード。どちらも無いか、両方あれば、資料の後にコードを調べる。
fn default_targets(root: &Path, given: &ParsedArgs) -> Vec<String> {
    let (docs, code) = (given.is_on("docs"), given.is_on("code"));
    let mut targets = if docs || !code { documents(root) } else { vec![] };
    if code || !docs {
        targets.extend(code_files(root));
    }
    targets
}

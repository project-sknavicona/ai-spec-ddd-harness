//! sdh new：仕様のファイルのひな型を、次の番号で作る。

use std::io::Write;

use super::{EXIT_OK, EXIT_USAGE, ROOT_HELP, load_or_report};
use crate::foundation::domain::args::{CommandOptions, ParsedArgs};
use crate::specification::application::create::{NewElement, create};
use crate::specification::domain::numbering::is_keyword;
use crate::specification::domain::spec::Spec;
use crate::specification::domain::templates::{ChangeWords, StoryWords};
use crate::specification::domain::vocabulary::CHANGE_CAUSES;

fn options(kind: &str) -> CommandOptions {
    CommandOptions::new(&format!("new {kind}"))
        .text("root", ".", ROOT_HELP)
        .text("affects", "", "変更要求が影響する要素（コンマ区切り。change のとき必須）")
        .text("source", "", "変更要求の出典（観測記録の ID か課題の番号。change のとき必須）")
        .text("key", "", "ID の後ろに付けるキーワード（英大文字。例：DOOD。何のための要素かが ID だけで分かるように付ける）")
        .text("cause", "", "変更要求の原因の種類（environment・learning・correction。change のとき。省くと、ひな型にコメントで残す）")
        .text("as", "", "ストーリーの「誰として」（story のとき。人の言葉のまま）")
        .text("want", "", "ストーリーの「何をしたい」（story のとき。人の言葉のまま）")
        .text("so-that", "", "ストーリーの「なぜなら」（story のとき。人の言葉のまま）")
        .text("story", "", "変更要求のもとになったストーリーの ID（change のとき。任意）")
}

pub fn new_element(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let Some((kind, rest)) = args.split_first() else {
        let _ = writeln!(stderr, "使い方: sdh new story|feature|flow|change|observation|adr [オプション]");
        return EXIT_USAGE;
    };
    let Some(given) = options(kind).parse(rest, stderr) else { return EXIT_USAGE };
    let keyword = given.text("key");
    if !keyword.is_empty() && !is_keyword(keyword) {
        let _ = writeln!(stderr, "--key {keyword} は使えません（英大文字で始まる語を - でつなぐ。例：DOOD、SELF-UPDATE）");
        return EXIT_USAGE;
    }
    let Some(loaded) = load_or_report(&given, stderr) else { return EXIT_USAGE };
    match requested(kind, &given, &loaded.spec).and_then(|element| create(&loaded, &element, keyword)) {
        Ok(path) => {
            let _ = writeln!(stdout, "作りました：{path}");
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(stderr, "{e}");
            EXIT_USAGE
        }
    }
}

/// 種類と引数から、作る要素を決める。
fn requested(kind: &str, given: &ParsedArgs, spec: &Spec) -> Result<NewElement, String> {
    let text = |name: &str| given.text(name).to_string();
    match kind {
        "story" => Ok(NewElement::Story(StoryWords { who: text("as"), want: text("want"), so_that: text("so-that") })),
        "feature" => Ok(NewElement::Feature),
        "flow" => Ok(NewElement::Flow),
        "change" => requested_change(given, spec).map(NewElement::Change),
        "observation" => Ok(NewElement::Observation),
        "adr" => Ok(NewElement::Decision),
        other => Err(format!("不明な種類です: {other}（story・feature・flow・change・observation・adr）")),
    }
}

fn requested_change(given: &ParsedArgs, spec: &Spec) -> Result<ChangeWords, String> {
    let text = |name: &str| given.text(name).to_string();
    let words = ChangeWords { affects: text("affects"), sources: text("source"), cause: text("cause"), story: text("story") };
    if words.affects.is_empty() || words.sources.is_empty() {
        return Err("sdh new change には --affects（影響する要素）と --source（出典）が要ります".into());
    }
    if !words.cause.is_empty() && !CHANGE_CAUSES.contains(&words.cause.as_str()) {
        return Err(format!("--cause {} は使えません（使えるのは {}）", words.cause, CHANGE_CAUSES.join("・")));
    }
    if !words.story.is_empty() && !spec.stories.iter().any(|s| s.value.id == words.story) {
        return Err(format!("--story {} はありません（sdh new story で先に作る）", words.story));
    }
    Ok(words)
}

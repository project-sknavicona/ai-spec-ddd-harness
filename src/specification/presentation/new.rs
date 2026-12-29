//! sdh new：仕様のファイルのひな型を、新しい番号で作る。`sdh new id` は、新しい ID だけを出す。

use std::io::Write;

use chrono::{DateTime, FixedOffset};

use super::{EXIT_OK, EXIT_USAGE, ROOT_HELP, load_or_report};
use crate::foundation::domain::args::{CommandOptions, ParsedArgs};
use crate::foundation::infrastructure::clock;
use crate::specification::application::create::{NewElement, create, unused_id};
use crate::specification::domain::numbering::{HANDWRITTEN_KINDS, is_keyword};
use crate::specification::domain::spec::Spec;
use crate::specification::domain::templates::{ChangeWords, StoryWords};
use crate::specification::domain::vocabulary::CHANGE_CAUSES;

const KEY_HELP: &str = "ID の後ろに付けるキーワード（英大文字。例：DOOD。何のための要素かが ID だけで分かるように付ける）";

fn options(kind: &str) -> CommandOptions {
    CommandOptions::new(&format!("new {kind}"))
        .text("root", ".", ROOT_HELP)
        .text("affects", "", "変更要求が影響する要素（コンマ区切り。change のとき必須）")
        .text("source", "", "変更要求の出典（観測記録の ID か課題の番号。change のとき必須）")
        .text("key", "", KEY_HELP)
        .text("cause", "", "変更要求の原因の種類（environment・learning・correction。change のとき。省くと、ひな型にコメントで残す）")
        .text("as", "", "ストーリーの「誰として」（story のとき。人の言葉のまま）")
        .text("want", "", "ストーリーの「何をしたい」（story のとき。人の言葉のまま）")
        .text("so-that", "", "ストーリーの「なぜなら」（story のとき。人の言葉のまま）")
        .text("story", "", "変更要求のもとになったストーリーの ID（change のとき。任意）")
}

pub fn new_element(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    new_element_at(clock::now(), args, stdout, stderr)
}

/// 時刻 now から番号を求めて実行する。
pub fn new_element_at(now: DateTime<FixedOffset>, args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let Some((kind, rest)) = args.split_first() else {
        let _ = writeln!(stderr, "使い方: sdh new story|feature|flow|change|observation|adr|id [オプション]");
        return EXIT_USAGE;
    };
    if kind == "id" {
        return new_id(now, rest, stdout, stderr);
    }
    let Some(given) = options(kind).parse(rest, stderr) else { return EXIT_USAGE };
    let Some(keyword) = keyword_or_report(&given, stderr) else { return EXIT_USAGE };
    let Some(loaded) = load_or_report(&given, stderr) else { return EXIT_USAGE };
    match requested(kind, &given, &loaded.spec).and_then(|element| create(&loaded, &element, keyword, now)) {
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

/// sdh new id：ファイルの中に手で書く要素の ID を、ファイルを作らずに出す。
fn new_id(now: DateTime<FixedOffset>, args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let options = CommandOptions::new("new id").text("root", ".", ROOT_HELP).text("key", "", KEY_HELP);
    let Some(given) = options.parse(args, stderr) else { return EXIT_USAGE };
    let [kind] = given.positional() else { return report_id_usage(stderr) };
    if !HANDWRITTEN_KINDS.contains(&kind.as_str()) {
        return report_id_usage(stderr);
    }
    let Some(keyword) = keyword_or_report(&given, stderr) else { return EXIT_USAGE };
    let Some(loaded) = load_or_report(&given, stderr) else { return EXIT_USAGE };
    match unused_id(&loaded, kind, keyword, now) {
        Ok(id) => {
            let _ = writeln!(stdout, "{id}");
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(stderr, "{e}");
            EXIT_USAGE
        }
    }
}

fn report_id_usage(stderr: &mut dyn Write) -> i32 {
    let _ = writeln!(stderr, "使い方: sdh new id {} [--key <キーワード>]", HANDWRITTEN_KINDS.join("|"));
    EXIT_USAGE
}

/// --key の値。使えない形なら、理由を出して None。
fn keyword_or_report<'a>(given: &'a ParsedArgs, stderr: &mut dyn Write) -> Option<&'a str> {
    let keyword = given.text("key");
    if keyword.is_empty() || is_keyword(keyword) {
        return Some(keyword);
    }
    let _ = writeln!(stderr, "--key {keyword} は使えません（英大文字で始まる語を - でつなぐ。例：DOOD、SELF-UPDATE）");
    None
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
        other => Err(format!("不明な種類です: {other}（story・feature・flow・change・observation・adr・id）")),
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

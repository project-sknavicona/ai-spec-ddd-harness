//! sdh story：ストーリーの一覧と、ストーリーから仕様への関連の木。

use std::collections::BTreeSet;
use std::io::Write;

use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, ROOT_HELP, load_or_report};
use crate::foundation::domain::args::CommandOptions;
use crate::specification::domain::spec::Spec;
use crate::specification::domain::story_tree::{TreeNode, all_trees, mermaid, sentence, story_node};

const USAGE: &str = "使い方: sdh story [list]　／　sdh story tree [<STORY-…>] [--format text|mermaid]";
const NO_STORY: &str = "ストーリーはまだありません（sdh new story で作る）";

pub fn story(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let (command, rest) = match args.first().map(String::as_str) {
        Some(command @ ("list" | "tree")) => (command, &args[1..]),
        _ => ("list", args),
    };
    let options = CommandOptions::new(&format!("story {command}"))
        .text("root", ".", ROOT_HELP)
        .text("format", "text", "出力の形（text・mermaid。mermaid は tree のときだけ）")
        .integer("depth", 0, "木の深さ（1：ストーリーと機能・変更要求まで、2：要求まで、3：受入基準・コンテキストまで。0 は全部）");
    let Some(given) = options.parse(rest, stderr) else { return EXIT_USAGE };
    let Ok(depth) = usize::try_from(given.integer("depth")) else {
        let _ = writeln!(stderr, "--depth は 0 以上です");
        return EXIT_USAGE;
    };
    let format = given.text("format");
    if !matches!(format, "text" | "mermaid") {
        let _ = writeln!(stderr, "--format は text か mermaid です");
        return EXIT_USAGE;
    }
    let Some(loaded) = load_or_report(&given, stderr) else { return EXIT_USAGE };
    let ids = given.positional();
    if command == "list" {
        if !ids.is_empty() {
            let _ = writeln!(stderr, "{USAGE}");
            return EXIT_USAGE;
        }
        print_list(&loaded.spec, stdout);
        return EXIT_OK;
    }
    let trees = match requested_trees(&loaded.spec, ids) {
        Ok(trees) => trees,
        Err(e) => {
            let _ = writeln!(stderr, "{e}");
            return EXIT_FAIL;
        }
    };
    if trees.is_empty() {
        let _ = writeln!(stdout, "{NO_STORY}");
        return EXIT_OK;
    }
    let trees: Vec<TreeNode> = trees.into_iter().map(|tree| tree.limited(depth)).collect();
    let shown = if format == "mermaid" { mermaid(&trees) } else { trees.iter().map(TreeNode::to_text).collect() };
    let _ = write!(stdout, "{shown}");
    EXIT_OK
}

fn print_list(spec: &Spec, stdout: &mut dyn Write) {
    if spec.stories.is_empty() {
        let _ = writeln!(stdout, "{NO_STORY}");
    }
    for story in spec.stories.iter().map(|s| &s.value) {
        let _ = writeln!(stdout, "{}  {}", story.id, sentence(story));
    }
}

/// 指定したストーリーの木。指定が無ければすべて。並びは、指定した順ではなくファイルの順。
fn requested_trees(spec: &Spec, ids: &[String]) -> Result<Vec<TreeNode>, String> {
    if ids.is_empty() {
        return Ok(all_trees(spec));
    }
    let mut requested = BTreeSet::new();
    for id in ids {
        let found = spec.stories_of(id);
        if found.is_empty() {
            return Err(format!("ストーリー {id} はありません"));
        }
        requested.extend(found.into_iter().map(|story| story.id.as_str()));
    }
    // 同じ ID のストーリーが 2 つあれば、それぞれの木を出す
    let stories = spec.stories.iter().map(|s| &s.value);
    Ok(stories.filter(|story| requested.contains(story.id.as_str())).map(|story| story_node(spec, story)).collect())
}

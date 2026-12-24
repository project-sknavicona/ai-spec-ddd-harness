//! sdh visual：AI の目視を検査する（verify）、目視をする部分を示す（plan）。sdh は AI を呼び出さない。

use std::io::Write;
use std::path::Path;

use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, ROOT_HELP, load_or_report};
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::domain::json::{self, JsonValue, ToJson};
use crate::observation::application;
use crate::observation::domain::visual_entry::{VisualEntry, VisualStatus};
use crate::observation::domain::visual_plan::{VisualNeed, VisualTask};

pub fn visual(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let Some((command @ ("verify" | "plan"), rest)) = args.split_first().map(|(command, rest)| (command.as_str(), rest)) else {
        let _ = writeln!(stderr, "使い方: sdh visual verify|plan [--root <パス>] [--format text|json]");
        return EXIT_USAGE;
    };
    let options = CommandOptions::new(&format!("visual {command}"));
    let options = options.text("root", ".", ROOT_HELP).text("format", "text", "出力の形（text / json）");
    let Some(given) = options.parse(rest, stderr) else { return EXIT_USAGE };
    let Some(loaded) = load_or_report(&given, stderr) else { return EXIT_USAGE };
    let is_json = given.text("format") == "json";
    let (shown, code) = if command == "plan" {
        let tasks = application::visual::plan(&loaded);
        (if is_json { json::pretty(&tasks.to_json()) } else { plan_text(&tasks) }, EXIT_OK)
    } else {
        verified(&application::visual::entries(Path::new(given.text("root"))), is_json)
    };
    let _ = write!(stdout, "{shown}");
    code
}

fn plan_text(tasks: &[VisualTask]) -> String {
    if tasks.is_empty() {
        return "目視が要る部分はありません\n".into();
    }
    let need = |need: VisualNeed| match need {
        VisualNeed::Stale => "目視が古い",
        VisualNeed::Missing => "目視が無い",
    };
    tasks.iter().map(|t| format!("{}  {}  {}\n", t.file, need(t.need), t.digest)).collect()
}

/// 検査の結果の表示と、終了コード。
fn verified(entries: &[VisualEntry], is_json: bool) -> (String, i32) {
    let count = |status: VisualStatus| entries.iter().filter(|e| e.status() == status).count();
    let invalid = count(VisualStatus::Invalid);
    let code = if invalid > 0 { EXIT_FAIL } else { EXIT_OK };
    let bad = entries.iter().filter(|e| e.status() != VisualStatus::Fresh);
    if is_json {
        return (json::pretty(&JsonValue::Array(bad.map(entry_json).collect())), code);
    }
    let mut out = format!("目視 {} 件：誤り {invalid} 件、古い {} 件\n", entries.len(), count(VisualStatus::Stale));
    for e in bad {
        let label = if e.status() == VisualStatus::Invalid { "誤り" } else { "古い" };
        out.push_str(&format!("[{label}] {}  {}\n", position(e), e.reason()));
    }
    (out, code)
}

fn entry_json(entry: &VisualEntry) -> JsonValue {
    JsonValue::object([
        ("file", JsonValue::str(position(entry))),
        ("status", JsonValue::str(entry.status().name())),
        ("reason", JsonValue::str(entry.reason())),
    ])
}

fn position(entry: &VisualEntry) -> String {
    format!("{}:{}", entry.file(), entry.line())
}

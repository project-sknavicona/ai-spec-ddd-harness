//! sdh external：外部の仕様書のコピーの一覧。
//! sdh はネットワークに接続しないので、コピーは取得しない。CI がこの一覧の取得元からコピーを更新する。

use std::io::Write;

use super::{EXIT_OK, EXIT_USAGE, ROOT_HELP, load_or_report};
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::domain::json::{self, JsonValue};
use crate::specification::domain::external_status::{CopyStatus, ExternalCopy, external_copies};

const USAGE: &str = "使い方: sdh external list [--format text|json]";

pub fn external(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let Some(("list", rest)) = args.split_first().map(|(command, rest)| (command.as_str(), rest)) else {
        let _ = writeln!(stderr, "{USAGE}");
        return EXIT_USAGE;
    };
    let options = CommandOptions::new("external list").text("root", ".", ROOT_HELP).text("format", "text", "出力の形（text / json）");
    let Some(given) = options.parse(rest, stderr) else { return EXIT_USAGE };
    if !given.positional().is_empty() {
        let _ = writeln!(stderr, "{USAGE}");
        return EXIT_USAGE;
    }
    let Some(loaded) = load_or_report(&given, stderr) else { return EXIT_USAGE };
    let copies = external_copies(&loaded.spec);
    let shown = if given.text("format") == "json" { to_json(&copies) } else { to_text(&copies) };
    let _ = write!(stdout, "{shown}");
    EXIT_OK
}

fn to_json(copies: &[ExternalCopy]) -> String {
    let item = |c: &ExternalCopy| {
        JsonValue::object([
            ("context", JsonValue::str(&c.context)),
            ("provider", JsonValue::str(&c.provider)),
            ("version", JsonValue::str(&c.version)),
            ("snapshot", JsonValue::str(&c.snapshot)),
            ("source", JsonValue::str(&c.source)),
            ("digest", JsonValue::str(&c.digest)),
            ("actual", JsonValue::str(&c.actual)),
            ("status", JsonValue::str(c.status.name())),
        ])
    };
    json::pretty(&JsonValue::object([("externals", JsonValue::Array(copies.iter().map(item).collect()))]))
}

fn to_text(copies: &[ExternalCopy]) -> String {
    if copies.is_empty() {
        return "外部のシステムはありません（context-map.yaml に external を書いたコンテキストが無い）\n".into();
    }
    let mut lines = vec![];
    for c in copies {
        lines.push(format!("{}（{}、バージョン {}）：{}", c.context, c.provider, c.version, status_text(c.status)));
        lines.push(format!("  コピー：{}", c.snapshot));
        lines.push(format!("  取得元：{}", if c.source.is_empty() { "（書いていない。コピーは人が取り直す）" } else { &c.source }));
        if c.status == CopyStatus::Changed {
            lines.push(format!("  仕様のハッシュ値：{}", c.digest));
        }
        // 仕様の digest に書く値。相手が sdh の案件なら、公開するイベントの部分だけの値なので、sha256sum とは違う
        if !c.actual.is_empty() {
            lines.push(format!("  コピーのハッシュ値：{}", c.actual));
        }
    }
    lines.join("\n") + "\n"
}

fn status_text(status: CopyStatus) -> &'static str {
    match status {
        CopyStatus::Unchanged => "コピーは仕様の前提どおり",
        CopyStatus::Changed => "コピーが仕様の前提と違う（相手の変更を確認する。sdh check の EXTERNAL-SNAPSHOT）",
        CopyStatus::Missing => "コピーが無い",
        CopyStatus::InvalidPlace => "コピーの保存場所が spec/external/ の下でない",
    }
}

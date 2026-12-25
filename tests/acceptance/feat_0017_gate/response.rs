//! フックの入出力の形、案件のルート、記録の追記、設定。

use std::collections::BTreeMap;

use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;

use super::project::*;
use crate::support::{Workspace, repo_file};

const MODEL_RECORD: &str = "spec/approvals/model.yaml";
const DENIED_RECORD: &str = "spec/approvals/model.yaml は sdh コマンドだけが書く記録です。AI は書き換えません";

#[test]
fn ac_0017_01_deny_json() {
    let w = plain();
    let output = write_to(MODEL_RECORD).before(&w, &Confirmed::default());
    let want = r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"spec/approvals/model.yaml は sdh コマンドだけが書く記録です。AI は書き換えません"}}"#;
    assert_eq!((output.code, output.stdout), (0, format!("{want}\n")));
}

#[test]
fn ac_0017_02_silent_allow() {
    let w = plain();
    let read = Tool { name: "Read", ..write_to("src/a.go") };
    for tool in [read, write_to("README.md"), bash("sdh check --format json")] {
        assert_silent(&tool.before(&w, &Confirmed::default()));
    }
}

#[test]
fn ac_0017_03_broken_input() {
    for event in ["pre-tool-use", "post-tool-use", "stop"] {
        let output = run(&[event], &Confirmed::default(), "{bad");
        assert_eq!((output.code, output.stdout.as_str()), (0, ""));
        assert!(output.stderr.starts_with("フックの入力を読めません"));
    }
}

#[test]
fn ac_0017_04_usage() {
    for args in [&[][..], &["bogus"], &["pre-tool-use", "extra"]] {
        let output = run(args, &Confirmed::default(), "{}");
        assert_eq!((output.code, output.stdout.as_str()), (2, ""));
        assert!(output.stderr.contains("使い方: sdh hook pre-tool-use|post-tool-use|stop"));
    }
}

#[test]
fn ac_0017_05_root() {
    let p = Workspace::empty();
    p.write("spec/harness.yaml", "format: sdh/harness@1\n").write("src/spec/x.txt", "");
    let record = p.join(MODEL_RECORD);
    let inside = write_to(record.to_str().unwrap()).json(&p.join("src"));
    assert_eq!(denied(&run(&["pre-tool-use"], &Confirmed::default(), &inside)).as_deref(), Some(DENIED_RECORD));
    let q = Workspace::empty();
    assert_silent(&write_to(MODEL_RECORD).before(&q, &Confirmed::default()));
}

/// 入力の `<` などは、標準出力ではそのまま、記録では \u003c の形で書く。
#[test]
fn ac_0017_43_entry() {
    let w = plain();
    let denied_record = denied(&write_to(MODEL_RECORD).before(&w, &Confirmed::default())).unwrap();
    denied(&write_to("spec/approvals/<b>.yaml").before(&w, &Confirmed::default())).unwrap();
    let log = w.read(".sdh/log/hook.ndjson");
    println!("実際: hook.ndjson={log}");
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 2);
    let JsonValue::Object(items) = json_read::parse(lines[0]).unwrap() else { panic!("{log}") };
    assert_eq!(items.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>(), ["at", "event", "reason", "tool"]);
    let texts: Vec<&str> = items.iter().skip(1).map(|(_, value)| value.as_str().unwrap()).collect();
    assert_eq!(texts, ["PreToolUse", denied_record.as_str(), "Write"]);
    assert!(lines[1].contains(r"spec/approvals/\u003cb\u003e.yaml"));
    let ignored = w.read(".sdh/log/.gitignore");
    println!("実際: .gitignore={ignored}");
    assert!(ignored.lines().any(|line| line == "*"));
}

#[test]
fn ac_0017_44_unwritable() {
    let w = plain();
    w.write(".sdh", "通常のファイル");
    assert_eq!(denied(&write_to(MODEL_RECORD).before(&w, &Confirmed::default())).as_deref(), Some(DENIED_RECORD));
    assert_eq!(w.read(".sdh"), "通常のファイル");
}

#[test]
fn ac_0017_45_matchers() {
    let config = json_read::parse(&repo_file("hooks/hooks.json")).unwrap();
    let Some(JsonValue::Object(events)) = config.get("hooks") else { panic!("hooks が無い") };
    let mut found = BTreeMap::new();
    for (event, groups) in events {
        let [group] = groups.as_array().unwrap() else { panic!("{event} の設定が 1 つではない") };
        let [command] = group.get("hooks").and_then(JsonValue::as_array).unwrap() else { panic!("{event} のコマンドが 1 つではない") };
        let matcher = group.get("matcher").and_then(JsonValue::as_str);
        found.insert(event.as_str(), (matcher, command.get("command").and_then(JsonValue::as_str).unwrap()));
    }
    println!("実際: hooks.json={found:?}");
    let want = BTreeMap::from([
        ("PreToolUse", (Some("Write|Edit|MultiEdit|NotebookEdit|Bash"), "\"${CLAUDE_PLUGIN_ROOT}/bin/sdh\" hook pre-tool-use")),
        ("PostToolUse", (Some("Write|Edit|MultiEdit|Bash"), "\"${CLAUDE_PLUGIN_ROOT}/bin/sdh\" hook post-tool-use")),
        ("Stop", (None, "\"${CLAUDE_PLUGIN_ROOT}/bin/sdh\" hook stop")),
    ]);
    assert_eq!(found, want);
}

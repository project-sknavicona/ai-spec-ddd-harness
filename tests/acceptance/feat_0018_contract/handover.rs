//! フックが約束を渡すこと：渡すファイル、同じセッションの 2 回目、長さ。

use sdh::foundation::domain::digest::sha256_labeled;
use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;
use sdh::gate::domain::once_per_session::OncePerSession;
use sdh::verdict::domain::confirmed::SignoffKind::Approval;

use super::text;
use crate::feat_0017_gate::project::{Confirmed, Tool, assert_silent, bash, denied, text_at, with_feature, write_to};
use crate::support::Workspace;

const HEAD: &str = "sdh contract：このファイルを書くときに守る約束です（仕様から集めたもの。判定は sdh check）。\n";
const FILE: &str = "src/a/x.go";

/// 機能仕様があり、src/a/** がコンテキスト a の domain に対応する案件。
fn project() -> Workspace {
    let w = with_feature();
    let field = "format: sdh/field@1\ncontexts: [a]\ncode:\n  include: [src/**]\n  contexts:\n    - { match: \"src/a/**\", context: a, layer: domain }\n";
    w.write("spec/field.yaml", field);
    w
}

fn approved() -> Confirmed {
    Confirmed::default().valid("feature", Approval)
}

/// セッション session で FILE を書く前に、渡された約束。渡されなければ None。
fn handed(w: &Workspace, session: &str) -> Option<String> {
    let output = Tool { session, ..write_to(FILE) }.before(w, &approved());
    assert_eq!((output.code, output.stderr.as_str()), (0, ""));
    let context = text_at(&output, &["hookSpecificOutput", "additionalContext"]);
    assert_eq!(context.is_none(), output.stdout.is_empty());
    context
}

#[test]
fn ac_0018_20_context() {
    let w = project();
    let output = write_to(FILE).before(&w, &approved());
    let json = json_read::parse(output.stdout.trim()).unwrap();
    let Some(JsonValue::Object(items)) = json.get("hookSpecificOutput") else { panic!("{}", output.stdout) };
    assert_eq!(items.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>(), ["additionalContext", "hookEventName"]);
    assert_eq!(items[0].1, JsonValue::str(format!("{HEAD}{}", text(&w, FILE))));
    assert_eq!(items[1].1, JsonValue::str("PreToolUse"));
}

#[test]
fn ac_0018_21_not_given() {
    let w = project();
    for tool in [write_to("src/b/y.go"), write_to("README.md"), bash("echo x > src/a/x.go")] {
        assert_silent(&tool.before(&w, &approved()));
    }
}

#[test]
fn ac_0018_22_denied() {
    let output = write_to(FILE).before(&project(), &Confirmed::default());
    assert!(denied(&output).is_some());
    assert_eq!(text_at(&output, &["hookSpecificOutput", "additionalContext"]), None);
}

#[test]
fn ac_0018_23_repeat() {
    let w = project();
    let first = handed(&w, "S1").unwrap();
    assert_eq!(handed(&w, "S1"), None);
    assert_eq!(handed(&w, "S2"), Some(first.clone()));
    let record = w.read(".sdh/log/contract/S1");
    println!("実際: 渡した記録={record}");
    assert_eq!(record, format!("{FILE}\t{}\n", sha256_labeled(first.as_bytes())));
}

#[test]
fn ac_0018_24_changed() {
    let w = project();
    let first = handed(&w, "S1").unwrap();
    w.write("spec/decisions/ADR-0001.md", "---\nformat: sdh/decision@1\nid: ADR-0001\ntitle: 決めたこと\nrelates_to: [a]\n---\n");
    let second = handed(&w, "S1").unwrap();
    assert_ne!(first, second);
    assert!(second.contains("設計判断 ADR-0001「決めたこと」"));
}

#[test]
fn ac_0018_25_no_record() {
    let (no_session, no_folder) = (project(), project());
    no_folder.write(".sdh", "通常のファイル");
    for (w, session) in [(&no_session, ""), (&no_folder, "S1")] {
        assert!(handed(w, session).is_some());
        assert!(handed(w, session).is_some());
    }
}

#[test]
fn ac_0018_26_boundary() {
    // 1 行が 50 文字（改行を含む）の約束。
    let contract = |chars: usize| -> String { "あ".repeat(49).chars().chain(['\n']).cycle().take(chars).collect() };
    let policy = OncePerSession::default();
    assert_eq!(policy.excerpt(&contract(6000), "f.go"), contract(6000));
    // 6,001 文字の約束では、6,000 文字めが改行
    let cut = policy.excerpt(&contract(6001), "f.go");
    let notice = "…（長いので途中まで。全体は sdh contract f.go）\n";
    let kept = cut.strip_suffix(notice).unwrap();
    println!("実際: 残した文字数={}", kept.chars().count());
    assert_eq!(kept, contract(6000));
    // 改行の位置がずれていれば、その前の行までにする
    let shifted = format!("1{}", contract(6000));
    let kept = policy.excerpt(&shifted, "f.go");
    let kept = kept.strip_suffix(notice).unwrap();
    println!("実際: 残した文字数={}", kept.chars().count());
    assert_eq!(kept, format!("1{}", contract(5950)));
}

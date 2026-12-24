//! Claude Code がフックに渡す値。

use crate::foundation::domain::json::JsonValue;

/// フックの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookEvent {
    /// ツールの実行の前
    PreToolUse,
    /// ツールの実行の後
    PostToolUse,
    /// 作業の終わり
    Stop,
}

impl HookEvent {
    /// `sdh hook` の引数から読む。
    pub fn from_argument(argument: &str) -> Option<HookEvent> {
        match argument {
            "pre-tool-use" => Some(HookEvent::PreToolUse),
            "post-tool-use" => Some(HookEvent::PostToolUse),
            "stop" => Some(HookEvent::Stop),
            _ => None,
        }
    }

    /// Claude Code での名前。
    pub fn name(self) -> &'static str {
        match self {
            HookEvent::PreToolUse => "PreToolUse",
            HookEvent::PostToolUse => "PostToolUse",
            HookEvent::Stop => "Stop",
        }
    }
}

/// フックの入力のうち、判定に使う部分。
#[derive(Debug, Clone, PartialEq)]
pub struct HookInput {
    pub tool_name: String,
    tool_input: JsonValue,
    /// AI の作業フォルダー
    pub cwd: String,
    /// 作業の終わりに差し戻した後の、2 回目の呼び出しか
    pub stop_hook_active: bool,
    pub session_id: String,
}

impl HookInput {
    /// JSON から読む。形の違う項目は、空として扱う。
    pub fn read(json: &JsonValue) -> HookInput {
        let text = |name: &str| item(json, name).and_then(JsonValue::as_str).unwrap_or_default().to_string();
        HookInput {
            tool_name: text("tool_name"),
            tool_input: item(json, "tool_input").cloned().unwrap_or(JsonValue::Null),
            cwd: text("cwd"),
            stop_hook_active: item(json, "stop_hook_active") == Some(&JsonValue::Bool(true)),
            session_id: text("session_id"),
        }
    }

    /// ツールの引数のうち、文字列の項目。無いか、文字列でなければ空。
    pub fn argument(&self, name: &str) -> &str {
        self.tool_input.get(name).and_then(JsonValue::as_str).unwrap_or_default()
    }

    /// ツールが書くファイル。NotebookEdit では `notebook_path` に入る。
    pub fn written_file(&self) -> &str {
        Some(self.argument("file_path")).filter(|path| !path.is_empty()).unwrap_or_else(|| self.argument("notebook_path"))
    }
}

/// いちばん外の項目。名前の大文字と小文字は区別せず、同じ項目が 2 つあれば後のものを使う。
fn item<'a>(json: &'a JsonValue, name: &str) -> Option<&'a JsonValue> {
    let JsonValue::Object(items) = json else { return None };
    items.iter().rev().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foundation::domain::json_read::parse;

    #[test]
    fn last_item_wins_and_wrong_types_are_empty() {
        let read = |json: &str| HookInput::read(&parse(json).unwrap());
        let input = read(r#"{"tool_name":"Read","TOOL_NAME":"Write","cwd":3,"tool_input":{"file_path":"","notebook_path":"n"},"stop_hook_active":"true"}"#);
        assert_eq!((input.tool_name.as_str(), input.cwd.as_str(), input.written_file(), input.stop_hook_active), ("Write", "", "n", false));
        assert_eq!(read("[]").argument("command"), "");
    }
}

//! GitHub Actions のイベントの読み取りと、ログの注記の書き方。
//! ほかのホスティングに対応するときは、これに当たるファイルを足す。

use super::git::GitCommand;
use super::json::JsonValue;
use super::json_read;

/// CI で確認するコミットの範囲。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommitRange {
    /// 基点のコミット。新しいブランチの最初の push では空。
    pub base: String,
    pub head: String,
    /// 既定のブランチの名前。プルリクエストと、既定のブランチへの push では空。
    pub default_branch: String,
}

impl CommitRange {
    /// 使える基点を返す。基点が空か、履歴に無い（履歴を書き換えて push した）ときは、既定のブランチから分かれたコミット。
    /// それも分からなければ空（履歴をすべて確認する、という意味）。
    pub fn usable_base(&self, git: &GitCommand) -> String {
        if !self.base.is_empty() && git(&["cat-file", "-e", &format!("{}^{{commit}}", self.base)]).is_ok() {
            return self.base.clone();
        }
        if self.default_branch.is_empty() {
            return String::new();
        }
        let head = if self.head.is_empty() { "HEAD" } else { &self.head };
        let default = format!("refs/remotes/origin/{}", self.default_branch);
        git(&["merge-base", head, &default]).unwrap_or_default().trim().to_string()
    }
}

/// イベントのファイルの内容から、範囲を読む。push は before から after、プルリクエストは base から head。
pub fn parse_event(text: &str) -> Result<CommitRange, String> {
    read_event(text).map_err(|e| format!("イベントのファイルを読めません: {e}"))
}

fn read_event(text: &str) -> Result<CommitRange, String> {
    let event = json_read::parse(text)?;
    if !matches!(event, JsonValue::Object(_) | JsonValue::Null) {
        return Err("オブジェクトではありません".into());
    }
    if let Some(pr) = object(&event, "pull_request")? {
        let sha = |side: &str| object(pr, side)?.map_or(Ok(String::new()), |x| string(x, "sha"));
        return Ok(CommitRange { base: sha("base")?, head: sha("head")?, default_branch: String::new() });
    }
    let before = string(&event, "before")?;
    let head = string(&event, "after")?;
    let default_branch = match item(&event, "repository") {
        Some(r @ JsonValue::Object(_)) => string(r, "default_branch")?,
        _ => String::new(),
    };
    let on_default = string(&event, "ref")? == format!("refs/heads/{default_branch}");
    Ok(CommitRange {
        // 新しいブランチの最初の push では、before が 0 だけの ID になる
        base: if before.bytes().all(|c| c == b'0') { String::new() } else { before },
        head,
        default_branch: if on_default { String::new() } else { default_branch },
    })
}

/// 項目を引く。名前の大文字と小文字は区別せず、同じ名前があれば後のものを使う。
fn item<'a>(v: &'a JsonValue, name: &str) -> Option<&'a JsonValue> {
    match v {
        JsonValue::Object(items) => items.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v),
        _ => None,
    }
}

fn string(v: &JsonValue, name: &str) -> Result<String, String> {
    match item(v, name) {
        None | Some(JsonValue::Null) => Ok(String::new()),
        Some(JsonValue::Str(s)) => Ok(s.clone()),
        Some(_) => Err(format!("{name} が文字列ではありません")),
    }
}

fn object<'a>(v: &'a JsonValue, name: &str) -> Result<Option<&'a JsonValue>, String> {
    match item(v, name) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(x @ JsonValue::Object(_)) => Ok(Some(x)),
        Some(_) => Err(format!("{name} がオブジェクトではありません")),
    }
}

/// ログの注記の 1 行（改行は付かない）。GitHub が、プルリクエストのファイルの行に表示する。
/// level は `error`・`warning`・`notice`。file が空ならファイルを、line が 0 なら行を書かない。
pub fn annotation(level: &str, file: &str, line: usize, message: &str) -> String {
    let message = message.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A");
    let place = match (file, line) {
        ("", _) => String::new(),
        (f, 0) => format!(" file={f}"),
        (f, n) => format!(" file={f},line={n}"),
    };
    format!("::{level}{place}::{message}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotations() {
        assert_eq!(annotation("error", "spec/a.yaml", 0, "a%b\nc"), "::error file=spec/a.yaml::a%25b%0Ac");
        assert_eq!(annotation("error", "", 3, "x"), "::error::x");
        assert_eq!(annotation("warning", "f", 3, "y"), "::warning file=f,line=3::y");
    }

    fn range(base: &str, head: &str, default_branch: &str) -> CommitRange {
        CommitRange { base: base.into(), head: head.into(), default_branch: default_branch.into() }
    }

    #[test]
    fn events() {
        assert_eq!(parse_event(r#"{"before":"a1","after":"b2"}"#), Ok(range("a1", "b2", "")));
        assert_eq!(parse_event(r#"{"before":"0000","after":"b2"}"#), Ok(range("", "b2", "")));
        assert_eq!(parse_event(r#"{"Before":"x","pull_request":{"base":{"sha":"B"},"head":{"sha":"H"}}}"#), Ok(range("B", "H", "")));
        assert_eq!(parse_event("null"), Ok(CommitRange::default()));
        for (src, reason) in [
            ("[]", "オブジェクトではありません"),
            (r#"{"before":1}"#, "before が文字列ではありません"),
            (r#"{"pull_request":1}"#, "pull_request がオブジェクトではありません"),
            (r#"{"pull_request":{"base":1}}"#, "base がオブジェクトではありません"),
        ] {
            assert_eq!(parse_event(src), Err(format!("イベントのファイルを読めません: {reason}")));
        }
    }

    #[test]
    fn base_falls_back_to_the_fork_point() {
        let git = |a: &[&str]| match a[0] {
            "merge-base" => Ok(format!("fork-of-{}\n", a[2])),
            _ if a[2].starts_with("a1") => Ok(String::new()),
            _ => Err("無い".to_string()),
        };
        assert_eq!(range("a1", "b2", "main").usable_base(&git), "a1");
        assert_eq!(range("", "b2", "main").usable_base(&git), "fork-of-refs/remotes/origin/main");
        assert_eq!(range("gone", "b2", "main").usable_base(&git), "fork-of-refs/remotes/origin/main");
        assert_eq!(range("gone", "b2", "").usable_base(&git), "");
    }
}

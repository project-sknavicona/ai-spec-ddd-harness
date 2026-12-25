//! 仕様の形式を、この sdh が読める版に移す手順。

use std::sync::LazyLock;

use regex::Regex;

use super::schema::FORMAT_VERSION;

/// ある種類の形式を、次の版へ移す手順。形式を変えるときは版を上げ、[`STEPS`] に加える。
struct Step {
    kind: &'static str,
    from: &'static str,
    apply: fn(&str) -> Result<String, String>,
}

/// 移す手順の一覧。今の形式の版は 1 だけなので、まだ無い。
const STEPS: &[Step] = &[];

static FORMAT_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^format:\s*sdh/([a-z-]+)@([0-9]+)\s*$").expect("形式の行の正規表現は正しい"));

/// 1 つのファイルをどうするか。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Migration {
    /// 今の版か、sdh の形式でない。何もしない
    Current,
    /// この sdh より新しい版（形式は `sdh/<種類>@<版>`）
    Newer { format: String },
    /// 古い版だが、移す手順が無い
    NoStep { format: String },
    /// 移した後の中身
    Moved { content: String },
    /// 手順はあるが、移せない。理由
    Failed(String),
}

/// 仕様のファイルの中身から、どう移すかを決める。
pub fn migrate(content: &str) -> Migration {
    let Some(written) = FORMAT_LINE.captures(content) else { return Migration::Current };
    let (kind, version) = (&written[1], &written[2]);
    if version == FORMAT_VERSION {
        return Migration::Current;
    }
    let format = format!("sdh/{kind}@{version}");
    if version.parse::<u64>().unwrap_or(0) > FORMAT_VERSION.parse().unwrap_or(0) {
        return Migration::Newer { format };
    }
    let mut steps = STEPS.iter().filter(|step| step.kind == kind && step.from == version).peekable();
    if steps.peek().is_none() {
        return Migration::NoStep { format };
    }
    match steps.try_fold(content.to_string(), |content, step| (step.apply)(&content)) {
        Ok(content) => Migration::Moved { content },
        Err(reason) => Migration::Failed(reason),
    }
}

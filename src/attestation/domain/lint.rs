//! 静的解析の結果。SARIF・go vet -json・cargo clippy・ESLint の出力を読み、指摘の一覧にする。

use super::project_paths::ProjectPaths;
use crate::foundation::domain::json::JsonValue;
use crate::foundation::domain::json_read;

/// 静的解析のツールが出した指摘。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LintFinding {
    pub tool: String,
    pub rule: String,
    /// error・warning・note
    pub level: String,
    /// 案件のルートからの相対パス
    pub file: String,
    pub line: u64,
    pub message: String,
}

/// 静的解析の結果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lint {
    /// 実行したツール。指摘が 0 件でも残す
    pub tools: Vec<String>,
    pub findings: Vec<LintFinding>,
}

impl Lint {
    fn of_tool(tool: &str) -> Lint {
        Lint { tools: vec![tool.into()], findings: vec![] }
    }

    /// ファイルの中身から形式を決めて読む。
    pub fn read(paths: &ProjectPaths, text: &str) -> Result<Lint, String> {
        let start = text.trim_start();
        let whole = || json_read::parse(start.trim_end()).ok();
        if start.starts_with('{')
            && let Some(runs) = whole().as_ref().and_then(|v| v.get("runs"))
        {
            return Ok(sarif(paths, runs));
        }
        if start.starts_with('[')
            && let Some(JsonValue::Array(files)) = whole()
            && (files.is_empty() || files.iter().any(|f| f.get("filePath").is_some()))
        {
            return Ok(eslint(paths, &files));
        }
        // 0.9.19 と同じ動き：指摘の無い cargo clippy の出力は、go vet の指摘として読む（spec/detail/FEAT-0024-COMPAT.md の「同じ動きにしたもの」）
        if ["\"reason\":\"compiler-message\"", "\"reason\": \"compiler-message\""].iter().any(|reason| text.contains(reason)) {
            return Ok(clippy(paths, text));
        }
        let has_package_line = text.lines().any(|line| line.starts_with("# "));
        if (has_package_line || start.starts_with('{'))
            && let Some(lint) = go_vet(paths, text, has_package_line)
        {
            return Ok(lint);
        }
        Err("静的解析の結果の形が分かりません（SARIF・go vet -json・cargo clippy --message-format=json・ESLint の JSON を読めます）".into())
    }

    /// 別の結果を加える。同じツールの名前は 1 回だけ残す。
    pub fn merge(&mut self, other: Lint) {
        for tool in other.tools {
            if !self.tools.contains(&tool) {
                self.tools.push(tool);
            }
        }
        self.findings.extend(other.findings);
    }

    /// 受領証の lint の項目。
    pub fn to_json(&self) -> JsonValue {
        let finding = |f: &LintFinding| {
            JsonValue::object([
                ("tool", JsonValue::str(&f.tool)),
                ("rule", JsonValue::str(&f.rule)),
                ("level", JsonValue::str(&f.level)),
                ("file", JsonValue::str(&f.file)),
                ("line", JsonValue::Int(f.line as i64)),
                ("message", JsonValue::str(&f.message)),
            ])
        };
        let findings = JsonValue::Array(self.findings.iter().map(finding).collect());
        JsonValue::object([("tools", JsonValue::strs(&self.tools)), ("findings", findings)])
    }

    /// 受領証の lint の項目を読む。tools が無ければ、静的解析は無いものとする。
    pub fn from_json(value: &JsonValue) -> Option<Lint> {
        let finding = |f: &JsonValue| LintFinding {
            tool: text(f, &["tool"]).into(),
            rule: text(f, &["rule"]).into(),
            level: text(f, &["level"]).into(),
            file: text(f, &["file"]).into(),
            line: number(f, &["line"]),
            message: text(f, &["message"]).into(),
        };
        let tools = value.get("tools")?.as_array()?.iter().filter_map(|t| t.as_str().map(str::to_string)).collect();
        Some(Lint { tools, findings: items(value, "findings").iter().map(finding).collect() })
    }
}

/// オブジェクトを、キーの順にたどった先の値。
fn at<'a>(value: &'a JsonValue, keys: &[&str]) -> Option<&'a JsonValue> {
    keys.iter().try_fold(value, |v, key| v.get(key))
}

/// たどった先の文字列。無ければ空。
fn text<'a>(value: &'a JsonValue, keys: &[&str]) -> &'a str {
    at(value, keys).and_then(JsonValue::as_str).unwrap_or("")
}

/// たどった先の数。無ければ 0。
fn number(value: &JsonValue, keys: &[&str]) -> u64 {
    at(value, keys).and_then(JsonValue::as_f64).unwrap_or(0.0) as u64
}

/// 項目の配列。無ければ空。
fn items<'a>(value: &'a JsonValue, key: &str) -> &'a [JsonValue] {
    value.get(key).and_then(JsonValue::as_array).unwrap_or(&[])
}

fn sarif(paths: &ProjectPaths, runs: &JsonValue) -> Lint {
    let mut lint = Lint::default();
    for run in runs.as_array().unwrap_or(&[]) {
        let tool = at(run, &["tool", "driver", "name"]).and_then(JsonValue::as_str).unwrap_or("sarif");
        let findings = items(run, "results").iter().map(|result| {
            let nowhere = JsonValue::Null;
            let place = items(result, "locations").first().and_then(|l| l.get("physicalLocation")).unwrap_or(&nowhere);
            LintFinding {
                tool: tool.into(),
                rule: text(result, &["ruleId"]).into(),
                level: result.get("level").and_then(JsonValue::as_str).unwrap_or("warning").into(),
                file: paths.relative(text(place, &["artifactLocation", "uri"])),
                line: number(place, &["region", "startLine"]),
                message: text(result, &["message", "text"]).into(),
            }
        });
        lint.merge(Lint { tools: vec![tool.into()], findings: findings.collect() });
    }
    lint
}

fn eslint(paths: &ProjectPaths, files: &[JsonValue]) -> Lint {
    let mut lint = Lint::of_tool("eslint");
    for file in files {
        let path = paths.relative(text(file, &["filePath"]));
        lint.findings.extend(items(file, "messages").iter().map(|message| LintFinding {
            tool: "eslint".into(),
            rule: text(message, &["ruleId"]).into(),
            level: if message.get("severity").and_then(JsonValue::as_f64).unwrap_or(1.0) >= 2.0 { "error" } else { "warning" }.into(),
            file: path.clone(),
            line: number(message, &["line"]),
            message: text(message, &["message"]).into(),
        }));
    }
    lint
}

/// 1 行に 1 つの JSON がある。コンパイラーの警告と誤りのうち、場所のあるものだけを読む（場所の無いものは件数のまとめ）。
fn clippy(paths: &ProjectPaths, text_of_file: &str) -> Lint {
    let mut lint = Lint::of_tool("clippy");
    for event in text_of_file.lines().filter_map(|line| json_read::parse(line).ok()) {
        let level = text(&event, &["message", "level"]);
        if text(&event, &["reason"]) != "compiler-message" || !matches!(level, "warning" | "error") {
            continue;
        }
        let Some(message) = event.get("message") else { continue };
        let spans = items(message, "spans");
        let primary = spans.iter().find(|span| matches!(span.get("is_primary"), Some(JsonValue::Bool(true))));
        let Some(span) = primary.or(spans.first()) else { continue };
        lint.findings.push(LintFinding {
            tool: "clippy".into(),
            rule: text(message, &["code", "code"]).into(),
            level: level.into(),
            file: paths.relative(text(span, &["file_name"])),
            line: number(span, &["line_start"]),
            message: text(message, &["message"]).into(),
        });
    }
    lint
}

/// go vet -json の出力。「# パッケージ」の行と、複数行の JSON が続く。
/// 指摘が無ければ「# パッケージ」の行だけになる。それも、実行した結果として受け取る。
fn go_vet(paths: &ProjectPaths, text: &str, has_package_line: bool) -> Option<Lint> {
    let mut lint = Lint::of_tool("go vet");
    let reports: Vec<JsonValue> = json_blocks(text).iter().filter_map(|block| json_read::parse(block.trim()).ok()).collect();
    let mut found_report = false;
    for report in &reports {
        let JsonValue::Object(packages) = report else { continue };
        found_report = true;
        for (_, analyzers) in packages {
            let JsonValue::Object(analyzers) = analyzers else { continue };
            for (rule, diagnostics) in analyzers {
                lint.findings.extend(diagnostics.as_array().unwrap_or(&[]).iter().map(|d| vet_finding(paths, rule, d)));
            }
        }
    }
    (found_report || has_package_line).then_some(lint)
}

fn vet_finding(paths: &ProjectPaths, rule: &str, diagnostic: &JsonValue) -> LintFinding {
    // 位置は「<ファイル>:<行>:<列>」
    let position = text(diagnostic, &["posn"]);
    let mut parts = position.rsplitn(3, ':').skip(1);
    let (file, line) = match (parts.next(), parts.next()) {
        (Some(line), Some(file)) => (file, line.parse().unwrap_or(0)),
        _ => (position, 0),
    };
    LintFinding {
        tool: "go vet".into(),
        rule: rule.into(),
        level: "warning".into(),
        file: paths.relative_go(file),
        line,
        message: text(diagnostic, &["message"]).into(),
    }
}

/// `{` で始まる行から、波括弧の数が合う行までを 1 つの塊として取り出す。閉じないまま終わる塊は返さない。
fn json_blocks(text: &str) -> Vec<String> {
    let (mut blocks, mut block, mut depth) = (vec![], String::new(), 0i32);
    for line in text.lines() {
        if depth == 0 && !line.trim_start().starts_with('{') {
            continue;
        }
        let count = |brace: char| line.matches(brace).count() as i32;
        depth += count('{') - count('}');
        block.push_str(line);
        block.push('\n');
        if depth <= 0 {
            depth = 0;
            blocks.push(std::mem::take(&mut block));
        }
    }
    blocks
}

//! sdh why：指摘の根拠（反例・設計判断・観測事実とその出典・位置）を出す。

use std::io::Write;
use std::path::Path;

use super::report_text::decision_text;
use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE};
use crate::foundation::domain::args::CommandOptions;
use crate::foundation::domain::json::{JsonValue, format_float};
use crate::observation::domain::fact::{Fact, FactId};
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::report::Report;

/// 判定の結果と、判定に使った観測事実。
pub struct Judged {
    pub report: Report,
    pub facts: Vec<Fact>,
}

/// judge は、案件のフォルダーを判定する処理。値を集めるのは confirmation なので、呼び出し側が渡す。
/// 検査できなければ、標準エラーに出す文を返す。
pub fn why(args: &[String], judge: &dyn Fn(&Path) -> Result<Judged, String>, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let options = CommandOptions::new("why").text("root", ".", "リポジトリの根").text("law", "", "法則の ID");
    let options = options.text("at", "", "指摘の位置（sdh check の結果の位置）");
    let Some(given) = options.parse(args, stderr) else { return EXIT_USAGE };
    let (law, at) = (given.text("law"), given.text("at"));
    if law.is_empty() {
        let _ = writeln!(stderr, "使い方: sdh why --law <法則> [--at <位置>]");
        return EXIT_USAGE;
    }
    let judged = match judge(Path::new(given.text("root"))) {
        Ok(judged) => judged,
        Err(reason) => {
            let _ = writeln!(stderr, "{reason}");
            return EXIT_USAGE;
        }
    };
    // 位置は、指摘の先頭の位置とだけ比べる
    let is_asked = |f: &&Finding| f.law == law && (at.is_empty() || f.trace.first().is_some_and(|first| first == at));
    let found: Vec<&Finding> = judged.report.findings.iter().filter(is_asked).collect();
    if found.is_empty() {
        let _ = writeln!(stderr, "その法則と位置の指摘はありません");
        return EXIT_FAIL;
    }
    for finding in found {
        let _ = write!(stdout, "{}", grounds(finding, &judged.facts));
    }
    EXIT_OK
}

/// 指摘 1 件の根拠。
fn grounds(finding: &Finding, facts: &[Fact]) -> String {
    let mut lines = vec![format!("[{}] {}（{}、主張の強さ：{}）", finding.law, finding.message, finding.gap.name(), finding.strength.name())];
    lines.extend(finding.counterexample.iter().map(|value| format!("  反例：{}", shown(value))));
    lines.extend(finding.decisions.iter().map(|decision| format!("  {}", decision_text(decision))));
    lines.extend(finding.facts.iter().map(|id| fact_text(id, facts)));
    lines.extend(finding.trace.iter().map(|at| format!("  位置：{at}")));
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// 観測事実と、その出典。同じ ID のもの（出典だけが違うもの）が 2 つ以上あれば、最後のものを出す（0.9.19 と同じ）。
fn fact_text(id: &FactId, facts: &[Fact]) -> String {
    let Some(fact) = facts.iter().rfind(|f| f.id() == id) else { return format!("  観測事実 {id}") };
    let (kind, value, origin) = (fact.kind().name(), shown(fact.value()), fact.origin().name());
    let head = format!("  観測事実 {id}：{kind} {} {} {value}", fact.subject(), fact.predicate());
    format!("{head}\n    出どころ：{}（{origin}、{}）", fact.source(), fact.evidence().observer)
}

/// 値を短く書く。項目の集まりは `map[名前:値 名前:値]`（名前の順）、一覧は `[値 値]`。
fn shown(value: &JsonValue) -> String {
    let joined = |items: Vec<String>| items.join(" ");
    match value {
        JsonValue::Null => "<nil>".into(),
        JsonValue::Bool(b) => b.to_string(),
        JsonValue::Int(i) => i.to_string(),
        JsonValue::Float(f) => format_float(*f),
        JsonValue::Str(s) => s.clone(),
        JsonValue::Array(items) => format!("[{}]", joined(items.iter().map(shown).collect())),
        JsonValue::Object(items) => {
            let mut items: Vec<&(String, JsonValue)> = items.iter().collect();
            items.sort_by(|a, b| a.0.cmp(&b.0));
            format!("map[{}]", joined(items.into_iter().map(|(name, value)| format!("{name}:{}", shown(value))).collect()))
        }
    }
}

//! 例の案件を判定する。値を集める confirmation の処理は通さず、仕様・仕様の観測事実・詳細だけを入れた入力を作る。
//! 確認の状態や受容が要るテストは、入力に値を足してから [`judge`] を呼ぶ。

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;

use sdh::attestation::application::environments::environment_records;
use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;
use sdh::observation::application::observe::observe;
use sdh::observation::domain::spec_facts::facts_from_spec;
use sdh::observation::domain::unobserved::Unobserved;
use sdh::specification::application::{details, load};
use sdh::specification::domain::detail::read_details;
use sdh::verdict::application::judge::judge;
use sdh::verdict::domain::finding::Finding;
use sdh::verdict::domain::input::{Baseline, JudgeInput, Observed};
use sdh::verdict::domain::report::Report;

use super::spec_project::SpecProject;
use super::{enter, repo_file};

/// メモリーの中の案件の、判定の入力。
pub fn input_of(project: &SpecProject) -> JudgeInput {
    let mut input = JudgeInput::of_spec(project.spec(), project.problems(), &project.tool_version);
    input.details = read_details(&input.spec, project.files(), false);
    input.observed.facts = facts_from_spec(&input.spec, &project.tool_version);
    input
}

/// フォルダーの案件の、判定の入力。仕様・コード解析・目視を観測する。
pub fn input_on_disk(root: &Path) -> JudgeInput {
    let version = "0.9.19";
    let loaded = load::load(root).unwrap_or_else(|_| panic!("{} に spec/ がありません", root.display()));
    let seen = observe(&loaded, version);
    let observed = Observed { facts: seen.facts, unobserved: seen.unobserved, tests_read: seen.tests_read, visual: seen.visual, visual_files: vec![] };
    let details = details::details(&loaded);
    let environments = environment_records(root, &loaded.spec);
    JudgeInput { details, observed, environments, ..JudgeInput::of_spec(loaded.spec.clone(), loaded.all_problems(version), version) }
}

/// 案件を判定し、結果の指摘と未観測・仮定を表示する。
pub fn judged(input: &JudgeInput) -> Report {
    let report = judge(input);
    println!("実際: 合否={} 指摘={:#?}", report.verdict.name(), lines(&report.findings.iter().collect::<Vec<_>>()));
    println!("実際: 未観測={:?} 仮定={:?}", report.unobserved, report.assumptions);
    report
}

/// メモリーの中の案件を判定する。
pub fn judged_project(project: &SpecProject) -> Report {
    judged(&input_of(project))
}

/// 本番の入口で `sdh check --format json` を動かす。終了コードと、標準出力の JSON。
pub fn checked(root: &Path) -> (i32, JsonValue) {
    let output = enter(&["check", "--root", root.to_str().unwrap(), "--format", "json"], "");
    println!("実際: check の終了コード={} 標準出力={} 標準エラー={}", output.code, output.stdout, output.stderr);
    (output.code, json_read::parse(&output.stdout).expect("check の JSON を読めません"))
}

/// JSON の一覧の項目 key。
pub fn listed<'a>(json: &'a JsonValue, key: &str) -> &'a [JsonValue] {
    json.get(key).and_then(JsonValue::as_array).unwrap_or_else(|| panic!("{key} の一覧が無い"))
}

/// 案件を基点にする。
pub fn baseline(project: &SpecProject) -> Baseline {
    Baseline { commit: "HEAD".into(), spec: Some(project.spec()) }
}

/// 基点と今の案件を渡して判定する。
pub fn judged_from(base: &SpecProject, now: &SpecProject) -> Report {
    judged(&JudgeInput { base: Some(baseline(base)), ..input_of(now) })
}

/// 法則の指摘だけを取り出す。
pub fn of_law<'a>(report: &'a Report, law: &str) -> Vec<&'a Finding> {
    report.findings.iter().filter(|f| f.law == law).collect()
}

/// 法則の指摘のメッセージ。
pub fn messages<'a>(report: &'a Report, law: &str) -> Vec<&'a str> {
    of_law(report, law).into_iter().map(|f| f.message.as_str()).collect()
}

/// 法則の未観測。what に法則の ID が入っているものを返す。
pub fn unobserved_of<'a>(report: &'a Report, law: &str) -> Vec<&'a Unobserved> {
    report.unobserved.iter().filter(|u| u.what.contains(law)).collect()
}

/// 指摘を「重大さ 法則 位置 メッセージ」の 1 行にする。
pub fn lines(findings: &[&Finding]) -> Vec<String> {
    findings.iter().map(|f| format!("{} {} {} {}", f.severity.name(), f.law, f.trace.join(","), f.message)).collect()
}

/// 詳細（spec/detail/<機能>.md）の「### <法則>」の節に書いてある、メッセージと問い。
/// 期待する文を詳細から読むので、テストに同じ文を写さずに済む。使っていない文も分かる。
/// 表に「法則」の列があれば、節の見出しの代わりにその法則にする。「問い」の列が無い表は、仕様の形の誤り（[`FormValue`]）の問いにする。
pub struct DetailTexts {
    texts: Vec<DetailText>,
    used: RefCell<BTreeSet<usize>>,
}

struct DetailText {
    law: String,
    message: String,
    question: String,
}

impl DetailTexts {
    pub fn read(feature: &str) -> DetailTexts {
        let detail = repo_file(&format!("spec/detail/{feature}.md"));
        let mut texts = vec![];
        for section in detail.split("\n### ").skip(1) {
            let section = section.split("\n## ").next().unwrap();
            let (law, body) = section.split_once('\n').unwrap();
            let listed = |label: &str| body.lines().filter(|l| l.starts_with(&format!("- {label}"))).map(quoted).collect::<Vec<_>>();
            let question = listed("問い").first().cloned().unwrap_or_default();
            texts.extend(listed("メッセージ").into_iter().map(|message| (law, message, question.clone())));
            let mut columns = None;
            for row in body.lines().filter(|l| l.starts_with('|') && !l.starts_with("|---")) {
                let cells: Vec<&str> = row.split('|').map(str::trim).collect();
                let Some((of_row, message, question)) = columns else {
                    let column = |name: &str| cells.iter().position(|c| *c == name);
                    let message = column("メッセージ").unwrap_or_else(|| panic!("{law} の表に「メッセージ」の列が無い：{row}"));
                    columns = Some((column("法則"), message, column("問い")));
                    continue;
                };
                let law = of_row.map_or(law, |i| cells[i]);
                let question = match question.map(|i| cells[i]) {
                    None => FormValue::of(law).question,
                    Some("同上") => texts.last().map(|(_, _, q)| q.clone()).unwrap_or_default(),
                    Some(cell) => quoted(cell),
                };
                texts.push((law, quoted(cells[message]), question));
            }
        }
        let texts = texts.into_iter().map(|(law, message, question)| DetailText { law: law.to_string(), message, question }).collect();
        DetailTexts { texts, used: RefCell::default() }
    }

    /// 法則の文のうち、part を含むもの 1 つに、前から順に値を入れる。(メッセージ, 問い)。
    /// 2 つ以上あれば、part で終わるものにする。
    pub fn text(&self, law: &str, part: &str, message: &[&str], question: &[&str]) -> (String, String) {
        let mut found: Vec<usize> = (0..self.texts.len()).filter(|&i| self.texts[i].law == law && self.texts[i].message.contains(part)).collect();
        if found.len() > 1 {
            found.retain(|&i| self.texts[i].message.ends_with(part));
        }
        assert_eq!(found.len(), 1, "{law} の「{part}」を含む文");
        self.used.borrow_mut().insert(found[0]);
        let text = &self.texts[found[0]];
        (fill(&text.message, message), fill(&text.question, question))
    }

    /// まだ使っていない文を持つ法則。
    pub fn unused(&self) -> BTreeSet<&str> {
        let used = self.used.borrow();
        self.texts.iter().enumerate().filter(|(i, _)| !used.contains(i)).map(|(_, t)| t.law.as_str()).collect()
    }
}

/// 仕様の形の誤り（SPEC-SCHEMA・SPEC-ID）の、どのメッセージでも同じ値。詳細（FEAT-0001-SPECFORM）の「指摘の値」の表から読む。
#[derive(Debug, Clone, PartialEq)]
pub struct FormValue {
    pub gap: String,
    pub severity: String,
    pub strength: String,
    pub degree: f64,
    pub question: String,
}

impl FormValue {
    pub fn of(law: &str) -> FormValue {
        let detail = repo_file("spec/detail/FEAT-0001-SPECFORM.md").replace("\r\n", "\n");
        let section = detail.split_once("\n## 指摘の値\n").expect("「指摘の値」が無い").1.split("\n## ").next().unwrap();
        let mut rows = section.lines().filter(|l| l.starts_with('|')).map(|row| row.trim_matches('|').split('|').map(str::trim).collect::<Vec<_>>());
        assert_eq!(rows.next().unwrap(), ["法則", "gap", "severity", "strength", "degree", "問い"]);
        let row = rows.find(|cells| cells[0] == law).unwrap_or_else(|| panic!("「指摘の値」に {law} が無い"));
        let severity = match row[2] {
            "エラー" => "error",
            "警告" => "warning",
            other => panic!("{other} は重大さではない"),
        };
        FormValue { gap: row[1].into(), severity: severity.into(), strength: row[3].into(), degree: row[4].parse().unwrap(), question: quoted(row[5]) }
    }

    /// 指摘の値。
    pub fn found(f: &Finding) -> FormValue {
        let [gap, severity, strength] = [f.gap.name(), f.severity.name(), f.strength.name()].map(String::from);
        FormValue { gap, severity, strength, degree: f.degree, question: f.question.clone() }
    }
}

/// 行の中の、最初の `…` の中身。
fn quoted(line: &str) -> String {
    line.split('`').nth(1).unwrap_or_else(|| panic!("{line} に文が無い")).to_string()
}

/// 適合テストの期待する結果。数は、指摘の項目と比べられるよう、すべて小数の形にする。
pub fn expected(case: &str) -> JsonValue {
    let written = repo_file(&format!("conformance/testdata/cases/{case}/expected.json"));
    in_floats(json_read::parse(&written).expect("expected.json を読めません"))
}

fn in_floats(value: JsonValue) -> JsonValue {
    match value {
        JsonValue::Int(i) => JsonValue::Float(i as f64),
        JsonValue::Array(items) => JsonValue::Array(items.into_iter().map(in_floats).collect()),
        JsonValue::Object(items) => JsonValue::Object(items.into_iter().map(|(key, value)| (key, in_floats(value))).collect()),
        other => other,
    }
}

/// 詳細に書いた文の `<…>` に、前から順に値を入れる。`<…>` と値の数が違えば失敗する。
pub fn fill(template: &str, values: &[&str]) -> String {
    let mut parts = template.split('<');
    let mut text = parts.next().unwrap().to_string();
    let mut values = values.iter();
    for part in parts {
        let (_, rest) = part.split_once('>').unwrap_or_else(|| panic!("{template} の < が閉じていない"));
        text += values.next().unwrap_or_else(|| panic!("{template} に入れる値が足りない"));
        text += rest;
    }
    assert!(values.next().is_none(), "{template} に入れる値が多い");
    text
}

/// 述語と主語が当たる観測事実の ID。並びは観測事実の順。
pub fn fact_ids(input: &JudgeInput, predicate: &str, subject: &str) -> Vec<String> {
    let facts = input.observed.facts.iter().filter(|f| f.predicate() == predicate && f.subject() == subject);
    let ids: Vec<String> = facts.map(|f| f.id().as_str().to_string()).collect();
    assert!(!ids.is_empty(), "{subject} の {predicate} の観測事実が無い");
    ids
}

/// 指摘 1 件について、期待する値のすべて。
pub struct Want {
    pub law: &'static str,
    pub gap: &'static str,
    pub severity: &'static str,
    pub degree: f64,
    pub message: String,
    pub question: String,
    pub trace: Vec<String>,
    pub facts: Vec<String>,
}

impl Want {
    /// 法則とメッセージが当たる指摘がちょうど 1 件あり、どの項目も期待と同じであることを確かめる。
    pub fn check(&self, report: &Report) {
        let found: Vec<&Finding> = of_law(report, self.law).into_iter().filter(|f| f.message == self.message).collect();
        assert_eq!(found.len(), 1, "{} の「{}」", self.law, self.message);
        let f = found[0];
        println!("実際: {} の指摘={f:?}", self.law);
        assert_eq!((f.gap.name(), f.severity.name(), f.strength.name(), f.degree), (self.gap, self.severity, "verified", self.degree));
        assert_eq!(f.question, self.question);
        assert_eq!(f.trace, self.trace);
        assert_eq!(f.facts.iter().map(|id| id.as_str()).collect::<Vec<_>>(), self.facts);
    }
}

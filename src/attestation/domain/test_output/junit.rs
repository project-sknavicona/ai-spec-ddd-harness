//! JUnit の XML。Maven Surefire・Gradle・pytest・jest-junit・vitest が共通で使う要素だけを読む。
//! テストの名前は「クラス名#テスト名」にする。

use std::collections::BTreeMap;

use quick_xml::Reader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};

use super::{TestReport, limited};
use crate::attestation::domain::outcome::TestOutcome;

#[derive(Debug, Default)]
struct TestCase {
    class: String,
    name: String,
    failed: bool,
    skipped: bool,
    output: String,
}

/// 読んでいる途中の要素。
enum Element {
    /// testsuites か testsuite。中の testcase を、直下のものと、入れ子の testsuite のものに分けて持つ
    Suite { own: Vec<TestCase>, nested: Vec<TestCase> },
    Case(TestCase),
    SystemOut(String),
    Ignored,
}

impl Element {
    fn suite() -> Element {
        Element::Suite { own: vec![], nested: vec![] }
    }
}

/// XML の 1 ファイルを読んで report に加える。形が壊れていれば、何も加えずに Err を返す。
pub fn read(xml: &[u8], report: &mut TestReport) -> Result<(), String> {
    let mut outputs: BTreeMap<String, String> = BTreeMap::new();
    for case in cases(&String::from_utf8_lossy(xml))? {
        let test = format!("{}#{}", case.class, case.name);
        if !case.output.trim().is_empty() {
            let output = outputs.entry(test.clone()).or_default();
            if !output.is_empty() {
                output.push('\n');
            }
            output.push_str(&case.output);
        }
        let outcome = match (case.failed, case.skipped) {
            (true, _) => TestOutcome::Fail,
            (false, true) => TestOutcome::Skip,
            (false, false) => TestOutcome::Pass,
        };
        report.record(test, outcome);
    }
    report.evidence.extend(outputs.into_iter().map(|(test, output)| (test, limited(&output))));
    Ok(())
}

/// ルートの要素の中の testcase。ルートの後ろは読まない。
fn cases(xml: &str) -> Result<Vec<TestCase>, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_end_names = true;
    let mut open: Vec<Element> = vec![];
    // 中身の無いルート（`<testsuites/>`）を読んだ後の結果
    let mut empty_root = None;
    loop {
        let event = reader.read_event().map_err(|e| e.to_string())?;
        if empty_root.is_some() && matches!(event, Event::Start(_) | Event::Empty(_)) {
            break;
        }
        let is_empty_tag = matches!(event, Event::Empty(_));
        let closed = match event {
            Event::Start(tag) => {
                let element = start(open.last_mut(), &tag)?;
                open.push(element);
                continue;
            }
            Event::Empty(tag) => start(open.last_mut(), &tag)?,
            Event::End(_) => open.pop().ok_or("閉じる要素がありません")?,
            Event::Eof if open.is_empty() => break,
            Event::Eof => return Err("unexpected EOF".into()),
            text => {
                if let Some(Element::SystemOut(output)) = open.last_mut() {
                    push_text(output, text)?;
                }
                continue;
            }
        };
        match open.last_mut() {
            Some(parent) => close(parent, closed),
            None if is_empty_tag => empty_root = Some(vec![]),
            None => return Ok(if let Element::Suite { own, nested } = closed { own.into_iter().chain(nested).collect() } else { vec![] }),
        }
    }
    empty_root.ok_or_else(|| "EOF".to_string())
}

/// 始まった要素を、親の要素に応じて読む。ルートは、名前が何であっても testsuites とみなす。
fn start(parent: Option<&mut Element>, tag: &BytesStart) -> Result<Element, String> {
    let name = String::from_utf8_lossy(tag.local_name().as_ref()).into_owned();
    Ok(match (parent, name.as_str()) {
        (None, _) | (Some(Element::Suite { .. }), "testsuite") => Element::suite(),
        (Some(Element::Suite { .. }), "testcase") => Element::Case(test_case(tag)?),
        (Some(Element::Case(_)), "system-out") => Element::SystemOut(String::new()),
        (Some(Element::Case(case)), child) => {
            case.failed |= matches!(child, "failure" | "error");
            case.skipped |= child == "skipped";
            Element::Ignored
        }
        _ => Element::Ignored,
    })
}

fn test_case(tag: &BytesStart) -> Result<TestCase, String> {
    let mut case = TestCase::default();
    for attribute in tag.attributes() {
        let attribute = attribute.map_err(|e| e.to_string())?;
        let target = match attribute.key.local_name().as_ref() {
            b"name" => &mut case.name,
            b"classname" => &mut case.class,
            _ => continue,
        };
        *target = attribute.unescape_value().map_err(|e| e.to_string())?.into_owned();
    }
    Ok(case)
}

/// 終わった要素を、親の要素に入れる。
fn close(parent: &mut Element, closed: Element) {
    match (parent, closed) {
        (Element::Suite { nested, .. }, Element::Suite { own, nested: deeper }) => nested.extend(own.into_iter().chain(deeper)),
        (Element::Suite { own, .. }, Element::Case(case)) => own.push(case),
        (Element::Case(case), Element::SystemOut(output)) => {
            if !case.output.is_empty() {
                case.output.push('\n');
            }
            case.output.push_str(&output);
        }
        _ => {}
    }
}

/// system-out の中の、文字・CDATA・文字の参照（`&lt;` など）を加える。
fn push_text(output: &mut String, event: Event) -> Result<(), String> {
    match event {
        Event::Text(text) => output.push_str(&text.decode().map_err(|e| e.to_string())?),
        Event::CData(text) => output.push_str(&text.decode().map_err(|e| e.to_string())?),
        Event::GeneralRef(reference) => output.push_str(&referred(&reference)?),
        _ => {}
    }
    Ok(())
}

/// 文字の参照が指す文字。知らない名前なら、書いてあるまま返す。
fn referred(reference: &BytesRef) -> Result<String, String> {
    if let Ok(Some(c)) = reference.resolve_char_ref() {
        return Ok(c.to_string());
    }
    let name = reference.decode().map_err(|e| e.to_string())?;
    Ok(resolve_predefined_entity(&name).map_or_else(|| format!("&{name};"), str::to_string))
}

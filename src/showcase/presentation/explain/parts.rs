//! 全文のページの分け方と、URL。人が読み切れるように、機能仕様は 1 つずつ、前の工程の再掲は別のページにする。

use super::escape::{code, esc, url_path};
use crate::showcase::domain::materials::{Materials, SourceText, StageMaterial};
use crate::specification::domain::bundle::{BundleName, Stage};

/// 分けない全文のページ。
pub const WHOLE: &str = "all";
/// 戦術設計のページ。
pub const MAIN: &str = "main";
/// 前の工程の再掲のページ。
pub const PREVIOUS: &str = "prev";
/// 品質の指標のページ。
pub const QUALITY: &str = "quality";
/// 分けずにすべてを作る。基点との比較に使い、ページとしては出さない。
pub const EVERYTHING: &str = "*";

/// 全文のページ 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailPart {
    /// URL に入れる名前。機能仕様のページは、機能仕様の ID
    pub key: String,
    pub title: String,
}

impl DetailPart {
    fn new(key: &str, title: impl Into<String>) -> DetailPart {
        DetailPart { key: key.to_string(), title: title.into() }
    }
}

/// その工程で書くファイルか。前の工程のファイルなら偽。
fn is_main_file(stage: Stage, path: &str) -> bool {
    let places: &[&str] = match stage {
        Stage::Model => &["spec/contexts/", "spec/laws.yaml", "spec/polestars.yaml"],
        Stage::Feature | Stage::Verify => &["spec/features/"],
        Stage::Change => &["spec/changes/"],
        Stage::Field | Stage::Strategy | Stage::Principles => &[],
    };
    places.iter().any(|place| path.starts_with(place))
}

/// 工程成果物の、全文のページ。並べる順。
pub fn detail_parts(given: &Materials, stage: &StageMaterial) -> Vec<DetailPart> {
    let of_stage = stage.name.stage();
    let (mut parts, previous) = match of_stage {
        Stage::Field | Stage::Strategy | Stage::Change | Stage::Principles => return vec![DetailPart::new(WHOLE, "本文")],
        Stage::Model => (vec![DetailPart::new(MAIN, "戦術設計")], "前の工程の再掲（検査範囲と戦略設計）"),
        Stage::Feature | Stage::Verify => {
            let features = given.spec.features.iter().filter(|d| stage.has_file(&d.path)).map(|d| &d.value);
            let pages = features.map(|f| DetailPart::new(&f.id, format!("機能仕様 {}：{}", f.id, f.title)));
            (pages.collect(), "前の工程の再掲（関わる流れと戦術設計）")
        }
    };
    if stage.files.iter().any(|file| !is_main_file(of_stage, &file.path)) {
        parts.push(DetailPart::new(PREVIOUS, previous));
    }
    if of_stage == Stage::Verify {
        parts.push(DetailPart::new(QUALITY, "品質の指標（合格の根拠・カバレッジ・静的解析）"));
    }
    parts
}

/// 全文のページに入るファイル。
pub fn part_files<'a>(given: &Materials, stage: &'a StageMaterial, part: &str) -> Vec<&'a SourceText> {
    let is_main = |file: &SourceText| is_main_file(stage.name.stage(), &file.path);
    let is_feature = |file: &SourceText| given.spec.features.iter().any(|d| d.path == file.path && d.value.id == part);
    let is_in_part = |file: &&SourceText| match part {
        EVERYTHING | WHOLE => true,
        MAIN => is_main(file),
        PREVIOUS => !is_main(file),
        _ => is_feature(file),
    };
    stage.files.iter().filter(is_in_part).collect()
}

/// 前の工程の再掲のページに出る場所の、id の始まり。
const PREVIOUS_PLACES: &[&str] =
    &["field-", "sec-field", "cm-", "sec-cm", "rel-", "tr-", "term-", "sec-glossary", "flow-", "e2e-", "sec-e2e-", "feat-flows", "reprint"];

/// 場所 id がある全文のページの名前。求めたページが無ければ、最初のページ。
pub fn part_of(given: &Materials, stage: &StageMaterial, id: &str) -> String {
    let parts = detail_parts(given, stage);
    let exists = |key: &str| parts.iter().any(|part| part.key == key);
    let key = match stage.name.stage() {
        Stage::Model if !PREVIOUS_PLACES.iter().any(|place| id.starts_with(place)) => MAIN,
        Stage::Feature | Stage::Verify => {
            let holds = |f: &crate::specification::domain::feature::Feature| {
                [format!("feat-{}", f.id), format!("why-{}", f.id), format!("sec-ac-other-{}", f.id)].iter().any(|own| own == id)
                    || f.requirements.iter().any(|r| id.strip_prefix("req-") == Some(&r.id))
                    || f.acceptance.iter().any(|a| id.strip_prefix("ac-") == Some(&a.id))
            };
            let feature = given.spec.features.iter().map(|d| &d.value).find(|f| holds(f) && exists(&f.id));
            feature.map_or(PREVIOUS, |f| f.id.as_str())
        }
        _ => PREVIOUS,
    };
    if exists(key) { key.to_string() } else { parts.first().map_or_else(|| WHOLE.to_string(), |part| part.key.clone()) }
}

/// 要判断事項の一覧の URL。
pub fn sheet_href(name: &BundleName) -> String {
    format!("/b/{}", url_path(&name.to_string()))
}

/// 概要の URL。
pub fn overview_href(name: &BundleName) -> String {
    format!("/s/{}", url_path(&name.to_string()))
}

/// 原文の URL。
pub fn raw_href(name: &BundleName) -> String {
    format!("/r/{}", url_path(&name.to_string()))
}

/// 全文のページの URL。id は、ページの中の場所（空ならページの先頭）。
pub fn detail_href(name: &BundleName, part: &str, id: &str) -> String {
    let place = if id.is_empty() { String::new() } else { format!("#{}", esc(id)) };
    format!("/d/{}/{}{place}", url_path(&name.to_string()), url_path(part))
}

/// ページが対象にするファイル。4 件以上なら畳む。
pub fn files_line(files: &[&SourceText]) -> String {
    match files.len() {
        0 => String::new(),
        1..=3 => {
            let list: Vec<String> = files.iter().map(|file| code(&file.path)).collect();
            format!("<p class=\"files\">対象のファイル：{}</p>", list.join(" "))
        }
        count => {
            let list: String = files.iter().map(|file| format!("<li>{}</li>", code(&file.path))).collect();
            format!("<details class=\"files\"><summary>対象のファイル：{count} 件</summary><ul>{list}</ul></details>")
        }
    }
}

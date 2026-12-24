//! zip の中のファイルの場所と、サーバーの URL を指すリンクの置き換え。

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::showcase::domain::page_url::PageUrl;
use crate::showcase::presentation::explain::escape::url_path;
use crate::showcase::presentation::explain::frame::link_to_combined_sheet;
use crate::showcase::presentation::portal::with_top_bar;
use crate::specification::domain::bundle::BundleName;

/// 工程成果物と、その全文のページの分け方の鍵。資料を作れない工程成果物では空。
pub struct FileLinks {
    bundles: Vec<BundleName>,
    parts: BTreeMap<String, Vec<String>>,
}

/// 工程成果物か、全文の部分の名前を、ファイル名にする。`:` は、Windows のファイル名に使えない。
fn file_name(name: &str) -> String {
    url_path(&name.replace(':', "-"))
}

impl FileLinks {
    pub fn new(parts: Vec<(BundleName, Vec<String>)>) -> FileLinks {
        FileLinks { bundles: parts.iter().map(|(name, _)| name.clone()).collect(), parts: parts.into_iter().map(|(name, keys)| (name.to_string(), keys)).collect() }
    }

    /// ページを書くファイル。zip の中の資料のフォルダーからのパス。zip に入れないものは None。
    pub fn file_of(&self, url: &PageUrl) -> Option<String> {
        let stage_file = |folder: &str, bundle: &str| self.parts.contains_key(bundle).then(|| format!("{folder}/{}.html", file_name(bundle)));
        Some(match url {
            PageUrl::Top => "index.html".into(),
            PageUrl::Stories => "stories/index.html".into(),
            PageUrl::Story(id) => format!("stories/{}.html", url_path(id)),
            PageUrl::Demos => "demo.html".into(),
            PageUrl::DemoFile(path) => format!("demo/{path}"),
            PageUrl::Index => "spec.html".into(),
            PageUrl::Decisions => "decisions.html".into(),
            PageUrl::Sheet(bundle) => return stage_file("changes", bundle),
            PageUrl::Checks(bundle) => return stage_file("checks", bundle),
            PageUrl::Overview(bundle) => return stage_file("design", bundle),
            PageUrl::Raw(bundle) => return stage_file("source", bundle),
            PageUrl::Detail { bundle, part } => {
                let mut keys = self.parts.get(bundle)?.iter();
                // 部分を指さないリンクは、最初の部分へ
                let key = keys.find(|key| part.is_empty() || *key == part)?;
                format!("fulltext/{}--{}.html", file_name(bundle), file_name(key))
            }
            PageUrl::Adr(id) => format!("adr/{id}.html"),
            PageUrl::Map => "map.html".into(),
            PageUrl::Visual => "visual.html".into(),
            PageUrl::SearchIndex => "search.js".into(),
            PageUrl::Audio(name) => format!("audio/{name}"),
        })
    }

    /// ページを、サーバー無しで読める形にする。file は、ページを書くファイル。
    pub fn relinked(&self, html: &str, file: &str) -> String {
        static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r##"\s(href|src|data-src|data-src0|data-idx)="(/[^"#]*)(#[^"]*)?""##).expect("リンクの正規表現は正しい"));
        let up = "../".repeat(file.matches('/').count());
        let html = link_to_combined_sheet(&with_top_bar(html), &self.bundles);
        let link = |found: &Captures| {
            let (name, target, place) = (&found[1], &found[2], found.get(3).map_or("", |place| place.as_str()));
            // 全工程の一覧に入った工程の /b/<工程> は、上で /j/ に変えてある。残っているのは、zip に無い工程
            let url = PageUrl::parse(target).filter(|url| *url != PageUrl::Decisions || target == "/j/");
            match url.and_then(|url| self.file_of(&url)) {
                Some(file) => format!(" {name}=\"{up}{file}{place}\""),
                // まだ作っていない工程などは zip に無いので、文字だけにする
                None if name == "href" => String::new(),
                None => found[0].to_string(),
            }
        };
        LINK.replace_all(&html, link).replace("\"/audio/", &format!("\"{up}audio/"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links() -> FileLinks {
        let name = |name: &str| BundleName::parse(name).unwrap();
        FileLinks::new(vec![
            (name("field"), vec!["all".into()]),
            (name("feature"), vec!["FEAT-0001".into(), "prev".into()]),
            (name("change:CHG-0001"), vec![]),
        ])
    }

    #[test]
    fn links_point_to_files() {
        let cases = [
            ("/spec/#k=x", "../spec.html#k=x"),
            ("/b/change:CHG-0001", "../changes/change-CHG-0001.html"),
            ("/b/field#s1", "../decisions.html#field--s1"),
            ("/c/field", "../checks/field.html"),
            ("/d/feature/", "../fulltext/feature--FEAT-0001.html"),
            ("/d/feature/prev#a", "../fulltext/feature--prev.html#a"),
            ("/st/STORY-0001", "../stories/STORY-0001.html"),
            ("/demo/#story", "../demo.html#story"),
        ];
        for (url, file) in cases {
            assert_eq!(links().relinked(&format!("<body><!--sdh-top-nav--><a href=\"{url}\">x</a>"), "checks/x.html"), format!("<body><!--sdh-top-nav--><a href=\"{file}\">x</a>"));
        }
    }

    #[test]
    fn link_without_a_file_becomes_text() {
        let html = "<!--sdh-top-nav--><a class=\"x\" href=\"/s/model\">m</a><a href=\"/b/verify\">v</a>{\"a\":\"/audio/0.wav\"}";
        assert_eq!(links().relinked(html, "index.html"), "<!--sdh-top-nav--><a class=\"x\">m</a><a>v</a>{\"a\":\"audio/0.wav\"}");
    }
}

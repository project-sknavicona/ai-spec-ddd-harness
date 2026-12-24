//! 本文を書き足しながら、指せる場所と目次を集める。

use super::escape::esc;
use super::multiline::{MultilineValues, basis_note};
use crate::showcase::domain::materials::Verified;
use crate::specification::domain::context_map::Basis;
use crate::verdict::domain::decision_point::common_reason::{CommonReason, ReasonClass};

/// ページの中の場所（HTML の id）と、その見出し。
pub type Place = (String, String);

/// 作ったページ。
#[derive(Debug, Clone)]
pub struct Rendered {
    pub html: String,
    pub places: Vec<Place>,
    /// 基点と比べたとき、追加した・変えた・削除した要素の数
    pub changes: Option<(usize, usize, usize)>,
    /// 読む量（字）。要判断事項の一覧だけで数え、ほかは 0
    pub chars: usize,
}

/// 書きかけの本文。
#[derive(Default)]
pub struct PageWriter<'a> {
    pub html: String,
    pub places: Vec<Place>,
    /// 目次に出す節
    pub sections: Vec<Place>,
    pub values: MultilineValues,
    /// 多くの要素に共通の理由。表では略す
    pub common: Option<CommonReason>,
    /// 実装と検証のときの、検証の結果
    pub verified: Option<&'a Verified>,
}

impl PageWriter<'_> {
    pub fn push(&mut self, html: &str) {
        self.html.push_str(html);
    }

    /// 要素に付ける id の属性。label は、リンクに添える名前。
    pub fn id(&mut self, id: &str, label: &str) -> String {
        if !self.places.iter().any(|(known, _)| known == id) {
            self.places.push((id.to_string(), label.to_string()));
        }
        format!(" id=\"{}\"", esc(id))
    }

    pub fn h2(&mut self, id: &str, title: &str) {
        let attribute = self.id(id, title);
        self.sections.push((id.to_string(), title.to_string()));
        self.push(&format!("<h2{attribute}>{}</h2>", esc(title)));
    }

    pub fn h3(&mut self, id: &str, title: &str) {
        self.h3_labeled(id, title, title);
    }

    /// 見出しと別の名前を、リンクに添える h3。
    pub fn h3_labeled(&mut self, id: &str, title: &str, label: &str) {
        let attribute = self.id(id, label);
        self.push(&format!("<h3{attribute}>{}</h3>", esc(title)));
    }

    pub fn table_head(&mut self, columns: &[&str]) {
        let cells: String = columns.iter().map(|column| format!("<th>{}</th>", esc(column))).collect();
        self.push(&format!("<div class=\"scroll\"><table><thead><tr>{cells}</tr></thead><tbody>"));
    }

    /// id のある表の行。
    pub fn tr(&mut self, id: &str, label: &str, cells: &[String]) {
        let attribute = self.id(id, label);
        let cells: String = cells.iter().map(|cell| format!("<td>{cell}</td>")).collect();
        self.push(&format!("<tr{attribute}>{cells}</tr>"));
    }

    pub fn table_end(&mut self) {
        self.push("</tbody></table></div>");
    }

    /// 理由の欄。共通の理由は略し、その要素だけの補足を目立たせる。
    pub fn rationale(&self, rationale: &str, basis: &[Basis]) -> String {
        let supplement = match self.common.as_ref().map(|common| common.classify(rationale)) {
            Some(ReasonClass::Common) => String::new(),
            Some(ReasonClass::Supplemented(supplement)) => format!("<span class=\"dim\">補足：</span>{}", self.values.text(supplement)),
            Some(ReasonClass::Missing | ReasonClass::Different) | None => return self.values.rationale(rationale, basis),
        };
        format!("<span class=\"cmn\" title=\"ページの先頭の「共通の理由」\">共通の理由</span>{supplement}{}", basis_note(basis))
    }

    /// 目次の HTML。
    pub fn contents(&self) -> String {
        self.sections.iter().map(|(id, title)| format!("<li><a href=\"#{}\">{}</a></li>", esc(id), esc(title))).collect()
    }
}

//! コンテキストと関係を、図と表で同じ名前と色で見せる。

use super::escape::esc;
use crate::showcase::domain::materials::Materials;
use crate::specification::domain::context_map::Relation;
use crate::specification::domain::feature::{Feature, Requirement};

/// コンテキストの色（Okabe と Ito の配色から、黒と黄を除いた 6 色）。並び順に割り当て、全部の図で同じ色を使う。
pub const CONTEXT_COLORS: [&str; 6] = ["#0072B2", "#E69F00", "#009E73", "#CC79A7", "#56B4E9", "#D55E00"];

/// 並びの index 番目のコンテキストの色。
pub fn color_at(index: usize) -> &'static str {
    CONTEXT_COLORS[index % CONTEXT_COLORS.len()]
}

/// コンテキストの色。無い名前なら、先頭の色。
pub fn context_color(given: &Materials, name: &str) -> &'static str {
    let map = given.spec.context_map.as_ref();
    color_at(map.and_then(|d| d.value.contexts.iter().position(|c| c.name == name)).unwrap_or(0))
}

/// コンテキストの見出し。無ければ名前。
pub fn context_title(given: &Materials, name: &str) -> String {
    let map = given.spec.context_map.as_ref();
    let title = map.and_then(|d| d.value.contexts.iter().find(|c| c.name == name)).map(|c| c.title.as_str());
    title.filter(|title| !title.is_empty()).unwrap_or(name).to_string()
}

/// コンテキストの名前。仕様の順。
pub fn context_names(given: &Materials) -> Vec<String> {
    given.spec.context_map.iter().flat_map(|d| &d.value.contexts).map(|c| c.name.clone()).collect()
}

/// コンテキストの色のラベル。
pub fn context_chip(given: &Materials, name: &str) -> String {
    format!("<span class=\"chip\" style=\"--c:{}\">{}</span>", context_color(given, name), esc(&context_title(given, name)))
}

/// コンテキストどうしの関係。
pub fn relations(given: &Materials) -> &[Relation] {
    given.spec.context_map.as_ref().map_or(&[], |d| &d.value.relations)
}

/// 逆向きの関係もあるか。
pub fn is_two_way(relations: &[Relation], relation: &Relation) -> bool {
    relations.iter().any(|other| other.upstream == relation.downstream && other.downstream == relation.upstream)
}

/// 機能の要求のうち、コンテキストに関わるもの。
pub fn requirements_in<'a>(feature: &'a Feature, context: &'a str) -> impl Iterator<Item = &'a Requirement> {
    feature.requirements.iter().filter(move |r| r.touches.as_ref().is_some_and(|touches| touches.context == context))
}

/// 機能の題名の、括弧の前まで。
pub fn short_title(title: &str) -> String {
    title.split(['（', '(']).next().unwrap_or(title).trim().to_string()
}

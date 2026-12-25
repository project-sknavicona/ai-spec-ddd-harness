//! 影響範囲の起点。

use std::collections::BTreeSet;

use crate::specification::domain::context_map::Basis;
use crate::specification::domain::spec::Spec;

/// 影響範囲の起点の指定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImpactOrigin<'a> {
    /// 変更要求の ID か、仕様の要素の ID・名前
    Element(&'a str),
    /// 根拠の参照先。この文字列を参照先に含む根拠を持つ要素が、起点になる
    Basis(&'a str),
}

/// 指定から決めた、起点の要素。
pub(super) struct Start {
    pub elements: Vec<String>,
    /// 一致した根拠（`ID（種類：参照先）`）
    pub basis: Vec<String>,
    /// 変更要求の affects から決めたか
    pub from_change: bool,
}

impl ImpactOrigin<'_> {
    fn text(&self) -> &str {
        match self {
            ImpactOrigin::Element(text) => text,
            ImpactOrigin::Basis(text) => text.trim(),
        }
    }

    /// 起点に、たどれる要素が 1 つも無い理由。
    pub(super) fn untraceable_reason(&self, spec: &Spec) -> String {
        let origin = self.text();
        let positions = &spec.positions;
        let is_policy = || spec.models.iter().any(|m| m.value.policies.iter().any(|p| p.name == origin));
        if positions.of_id(origin).is_some() || positions.names().any(|(name, _)| name == origin) || is_policy() {
            return format!(
                "起点 {origin} は仕様にありますが、影響をたどる規則がありません（コンテキスト・集約・値オブジェクト・公開契約の名前か、関係・流れ・要求・機能などの ID で指定してください）"
            );
        }
        format!("起点 {origin} が、仕様にも変更要求にもありません")
    }
}

impl Start {
    pub fn find(spec: &Spec, origin: ImpactOrigin) -> Result<Start, String> {
        match origin {
            ImpactOrigin::Element(id) => {
                let changes = spec.changes.iter().filter(|c| c.value.id == id);
                let affected: Vec<String> = changes.flat_map(|c| c.value.affects.clone()).collect();
                let from_change = !affected.is_empty();
                Ok(Start { elements: if from_change { affected } else { vec![id.to_string()] }, basis: vec![], from_change })
            }
            ImpactOrigin::Basis(_) => Start::with_basis(spec, origin.text()),
        }
    }

    fn with_basis(spec: &Spec, wanted: &str) -> Result<Start, String> {
        if wanted.is_empty() {
            return Err("根拠の参照先が空です".into());
        }
        let written = written_bases(spec);
        let mut start = Start { elements: vec![], basis: vec![], from_change: false };
        for (id, basis) in written.iter().filter(|(_, basis)| basis.r#ref.contains(wanted)) {
            start.basis.push(format!("{id}（{}：{}）", basis.kind, basis.r#ref));
            if !start.elements.iter().any(|known| known == id) {
                start.elements.push(id.to_string());
            }
        }
        if !start.elements.is_empty() {
            return Ok(start);
        }
        let known: BTreeSet<&str> = written.iter().map(|(_, basis)| basis.r#ref.as_str()).collect();
        let hint = if known.is_empty() {
            "仕様に根拠（basis）が 1 つも書かれていません".to_string()
        } else {
            format!("仕様に書かれている参照先：{}", known.into_iter().collect::<Vec<_>>().join("・"))
        };
        Err(format!("根拠 {wanted} を参照先に含む要素が、仕様にありません（{hint}）"))
    }
}

/// 仕様に書いた根拠のすべてと、それを持つ要素の ID。ID・種類・参照先の順。
fn written_bases(spec: &Spec) -> Vec<(&str, &Basis)> {
    fn of<'a>(id: &'a str, bases: &'a [Basis]) -> impl Iterator<Item = (&'a str, &'a Basis)> {
        bases.iter().map(move |basis| (id, basis))
    }
    let translations = spec.context_map.iter().flat_map(|m| &m.value.relations).flat_map(|r| &r.translations);
    let mut bases: Vec<(&str, &Basis)> = translations.flat_map(|t| of(&t.id, &t.basis)).collect();
    for model in spec.models.iter().map(|m| &m.value) {
        bases.extend(model.aggregates.iter().flat_map(|a| &a.invariants).flat_map(|i| of(&i.id, &i.basis)));
        bases.extend(model.policies.iter().flat_map(|p| of(&p.id, &p.basis)));
    }
    bases.extend(spec.features.iter().flat_map(|f| &f.value.requirements).flat_map(|r| of(&r.id, &r.basis)));
    bases.sort_by(|a, b| (a.0, &a.1.kind, &a.1.r#ref).cmp(&(b.0, &b.1.kind, &b.1.r#ref)));
    bases
}

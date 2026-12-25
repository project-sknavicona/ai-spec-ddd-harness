//! CONTRACT-VERSION：公開するイベントの項目が基点から変わったのに、バージョンが上がっていないか。
//! 仕様の宣言どうしを比べる。コードのイベントの形とは照合しない。

use std::collections::BTreeMap;

use super::live_change::NO_BASE;
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::model::Event;
use crate::specification::domain::position::Position;
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

pub fn check(input: &JudgeInput) -> LawOutcome {
    let Some(base) = input.base_spec() else {
        return LawOutcome { unobserved: vec![Unobserved::new("公開の契約の版（CONTRACT-VERSION）", NO_BASE)], ..Default::default() };
    };
    let after = events(&input.spec);
    let mut findings = vec![];
    for (name, (old, _)) in events(base) {
        // 消えたイベントと公開をやめたイベントは、稼働中なら SPEC-LIVE-CHANGE が見る
        let Some((new, at)) = after.get(&name).filter(|(new, _)| old.published && new.published && !new.name.is_empty()) else { continue };
        let (message, question) = if new.version < old.version {
            (
                format!("公開するイベント {name} の版が {} から {} に下がっています", old.version, new.version),
                "版を下げた理由は何ですか。受け取る側は、同じ版で中身が違うものを受け取ることになりませんか",
            )
        } else if new.version == old.version && fields(old) != fields(new) {
            (
                format!("公開するイベント {name} の中身（fields）が変わったのに、版が {} のままです", new.version),
                "版を上げますか。受け取る側が古い版のまま受け取れるよう、古い版も残しますか",
            )
        } else {
            continue;
        };
        findings.push(Finding::error("CONTRACT-VERSION", message, question).at([at]));
    }
    LawOutcome { findings, ..Default::default() }
}

/// `コンテキスト.名前` ごとのイベントと位置。同じ名前のイベントが 2 つあれば、後に書いたもの。
fn events(spec: &Spec) -> BTreeMap<String, (&Event, Position)> {
    let mut out = BTreeMap::new();
    for model in &spec.models {
        for event in &model.value.events {
            let at = spec.positions.of_name_in("event", &event.name, &model.path).cloned().unwrap_or_else(|| Position::file_only(&model.path));
            out.insert(format!("{}.{}", model.value.context, event.name), (event, at));
        }
    }
    out
}

/// 項目を `名前:型` にして並べたもの。並びだけの違いは、変わっていないとみなす。
fn fields(event: &Event) -> Vec<String> {
    let mut fields: Vec<String> = event.fields.iter().map(|f| format!("{}:{}", f.name, f.r#type)).collect();
    fields.sort();
    fields
}

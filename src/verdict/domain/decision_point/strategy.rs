//! 戦略設計の要判断事項：コンテキストの関係・変換・通しの約束・用語・システムの目的（S1〜S9）。

use std::collections::BTreeSet;

use super::DecisionKind::{Choice, Criterion, Outside};
use super::common_reason::{CommonReason, ReasonClass, decisions_to_read, first_part};
use super::reason_rules::OTHER_DECISION_MARK;
use super::wording::{context_label, first_sentence, or_none, shortened, tolerance_text};
use super::{DecisionItem, DecisionPoint, Material};
use crate::specification::domain::comments::comment_above_id;
use crate::specification::domain::context_map::{ContextMap, Relation};
use crate::specification::domain::document::Document;
use crate::specification::domain::flow::{EndToEnd, Flow};
use crate::specification::domain::spec::Spec;
use crate::specification::domain::vocabulary::basis_text;

const FLOWS_DIR: &str = "spec/flows/";

pub fn strategy_points(spec: &Spec) -> Vec<DecisionPoint> {
    let mut points = vec![];
    if let Some(map) = &spec.context_map {
        points.extend(unrelated_contexts(&map.value));
        points.extend(changing_translations(&map.value.relations));
    }
    points.extend(promises(spec));
    points.extend(flows_in_one_context(spec));
    points.extend(terms_with_meanings(spec));
    if let Some(map) = &spec.context_map {
        points.extend(missing_purpose(&map.value));
        points.extend(no_public_contracts(&map.value));
        points.extend(context_boundaries(spec, map));
    }
    points
}

/// S1：コンテキストが 2 つ以上あるのに、関係が無い。S2：どの関係にも出てこないコンテキスト。
fn unrelated_contexts(map: &ContextMap) -> Vec<DecisionPoint> {
    let (contexts, relations) = (&map.contexts, &map.relations);
    if relations.is_empty() {
        if contexts.len() < 2 {
            return vec![];
        }
        let title = format!("{} つのコンテキストの間に、関係が 1 つもありません。互いに独立でよいですか。", contexts.len());
        let advice = "独立でないなら、関係（上流・下流・型・やり取りする値）を書く。関係が無いと、コンテキストをまたぐずれを sdh コマンドが検査できない。";
        let names: Vec<&str> = contexts.iter().map(|c| c.name.as_str()).collect();
        return vec![DecisionPoint::new("S1", "cm-map", Choice, "relations", title, advice).evidence("コンテキスト", names.join(", "))];
    }
    let is_related = |name: &str| relations.iter().any(|r| r.upstream == name || r.downstream == name);
    let unrelated = contexts.iter().filter(|c| !is_related(&c.name)).map(|c| {
        let title = format!("コンテキスト `{}` は、どの関係にも出てきません。ほかと独立でよいですか。", c.name);
        DecisionPoint::new("S2", &format!("cm-ctx-{}", c.name), Choice, "relations", title, "独立でないなら、関係を書く。")
            .evidence("コンテキスト", format!("{}：{}", c.name, c.title))
    });
    unrelated.collect()
}

/// S3：値の規約が変わる変換。
fn changing_translations(relations: &[Relation]) -> Vec<DecisionPoint> {
    let mut points = vec![];
    for (relation, translation) in relations.iter().flat_map(|r| r.translations.iter().map(move |t| (r, t))) {
        let keys: BTreeSet<&String> = translation.from.keys().chain(translation.to.keys()).collect();
        let changed: Vec<&str> = keys.into_iter().filter(|k| translation.from.get(*k) != translation.to.get(*k)).map(String::as_str).collect();
        if changed.is_empty() {
            continue;
        }
        let (upstream, downstream) = (&relation.upstream, &relation.downstream);
        let title = format!("{upstream} → {downstream} で、{} の {} が変わります（{}）。この変換でよいですか。", translation.value, changed.join("・"), translation.id);
        let source = format!("relations の {} の translations", relation.id);
        let advice = "理由が業務の事情（相手の仕様・法令・契約）として正しいかを確認する。";
        let mut point = DecisionPoint::new("S3", &format!("tr-{}", translation.id), Outside, &source, title, advice);
        for key in changed {
            let [from, to] = [&translation.from, &translation.to].map(|rules| rules.get(key).map_or("―", String::as_str));
            point = point.evidence(key, format!("{from} → {to}"));
        }
        point = point.evidence("理由", or_none(&translation.rationale));
        if !translation.basis.is_empty() {
            point = point.evidence("根拠", basis_text(&translation.basis));
        }
        points.push(point);
    }
    points
}

/// S4：流れの通しの約束。共通の理由で決めた約束は、まとめて 1 つの問いにし、残りを流れごとに問う。
fn promises(spec: &Spec) -> Vec<DecisionPoint> {
    let all = || spec.flows.iter().flat_map(|f| f.value.end_to_end.iter().map(move |p| (&f.value, p)));
    let common = CommonReason::find(all().map(|(_, p)| p.rationale.as_str()));
    let is_common = |p: &EndToEnd| common.as_ref().is_some_and(|c| first_part(&p.rationale) == c.as_str());
    let mut points = vec![];
    if let Some(common) = &common {
        points.push(common_promises(common, &all().filter(|(_, p)| is_common(p)).collect::<Vec<_>>()));
    }
    for flow in &spec.flows {
        let own: Vec<&EndToEnd> = flow.value.end_to_end.iter().filter(|p| !is_common(p)).collect();
        if !own.is_empty() {
            points.push(promises_of_flow(flow, &own));
        }
    }
    points
}

fn place_of_promises(flow: &Flow) -> String {
    format!("sec-e2e-{}", flow.id)
}

/// 共通の理由で決めた約束。1 件以上ある。
fn common_promises(common: &CommonReason, promises: &[(&Flow, &EndToEnd)]) -> DecisionPoint {
    let tolerances: BTreeSet<String> = promises.iter().map(|(_, p)| tolerance_text(p.tolerance)).collect();
    let flows: BTreeSet<&str> = promises.iter().map(|(flow, _)| flow.id.as_str()).collect();
    let item = |(flow, promise): &(&Flow, &EndToEnd)| {
        let supplement = if let ReasonClass::Supplemented(text) = common.classify(&promise.rationale) { text } else { "" };
        let has_other_decision = common.is_other_decision(supplement);
        let mark = if has_other_decision { OTHER_DECISION_MARK } else { "" };
        let tolerance = if tolerances.len() == 1 { String::new() } else { format!("・許容差 {}", tolerance_text(promise.tolerance)) };
        let text = format!("{mark}{}（{}）{tolerance}：{}", promise.id, flow.id, first_sentence(&promise.statement));
        let note = if supplement.is_empty() { String::new() } else { format!("補足の理由：{}", first_sentence(supplement)) };
        (!has_other_decision, DecisionItem::new(text, note))
    };
    let mut items: Vec<(bool, DecisionItem)> = promises.iter().map(item).collect();
    items.sort_by(|a, b| (a.0, &a.1.text).cmp(&(b.0, &b.1.text)));
    let others = items.iter().filter(|(is_plain, _)| !is_plain).count();
    let (order, read_first) = if others > 0 {
        (
            "一覧は、補足の理由に共通の理由とは別の決定を含むもの（【補足に別の決定】）を先に並べている。時間が無ければ、それだけを読む。",
            format!("補足に別の決定を含む約束 {others} 件（一覧の先頭）"),
        )
    } else {
        (
            "一覧は ID の順。補足の理由は、共通の理由を前提に追加した、その約束だけの説明。",
            "補足に、共通の理由とは別の決定を書いた約束はありません（理由の文に書かれていない決定は、sdh コマンドでは見つけられない）".to_string(),
        )
    };
    let title = format!("{} 本の流れの通しの約束 {} 件を、共通の理由でまとめて決めています。この理由で、まとめて決めてよいですか。", flows.len(), promises.len());
    let advice = format!(
        "共通の理由が、これらの約束を決める理由として正しいかを確認する。{order}約束ごとの全文は本文（詳細）にある。許容差は、流れの始めと終わりの値の違い（ずれ）を、どこまで認めるかの上限。0 は、必ず一致させることを表す。"
    );
    let place = promises.first().map_or(String::new(), |(flow, _)| place_of_promises(flow));
    DecisionPoint::new("S4", &place, Criterion, FLOWS_DIR, title, &advice)
        .evidence("共通の理由", common.as_str())
        .evidence("許容差", tolerances.into_iter().collect::<Vec<_>>().join("・"))
        .evidence("先に読むもの", read_first)
        .items(items.into_iter().map(|(_, item)| item).collect())
        .materials(decisions_to_read(common.as_str()))
}

fn promises_of_flow(document: &Document<Flow>, promises: &[&EndToEnd]) -> DecisionPoint {
    let flow = &document.value;
    let title = format!("流れ {}（{}）の通しの約束 {} 件は、この内容でよいですか。", flow.id, flow.title, promises.len());
    let advice = "約束ごとに、許容差と理由が業務の約束として正しいかを確認する。許容差は、流れの始めと終わりの値の違い（ずれ）を、どこまで認めるかの上限。0 は、必ず一致させることを表す。";
    let route: Vec<&str> = flow.steps.iter().map(|s| s.context.as_str()).collect();
    let item = |p: &&EndToEnd| {
        DecisionItem::new(format!("{}（許容差 {}）：{}", p.id, tolerance_text(p.tolerance), p.statement), format!("理由：{}", or_none(&p.rationale)))
    };
    DecisionPoint::new("S4", &place_of_promises(flow), Criterion, &document.path, title, advice)
        .evidence("経路", route.join(" → "))
        .items(promises.iter().map(item).collect())
}

/// S5：1 つのコンテキストの中で完結する流れ。
fn flows_in_one_context(spec: &Spec) -> Option<DecisionPoint> {
    let flows = spec.flows.iter().map(|f| &f.value).filter(|f| f.steps.iter().all(|s| s.context == f.steps[0].context));
    let item = |flow: &Flow| {
        let context = flow.steps.first().map_or(String::new(), |s| context_label(spec, &s.context));
        DecisionItem::new(format!("{}：{}", flow.id, flow.title), format!("経由するコンテキスト：{context}"))
    };
    let items: Vec<DecisionItem> = flows.map(item).collect();
    if items.is_empty() {
        return None;
    }
    let title = format!("{} 本の流れは、1 つのコンテキストの中で完結しています。流れとして書いてよいですか。", items.len());
    let advice = "流れは、コンテキストの間で値が受け渡される順序。またがないなら、通しの約束をそのコンテキストの不変条件や方針として書けないかを見る。値が実際にはほかのコンテキストも経由するなら、経路に追加してもらう。";
    Some(DecisionPoint::new("S5", "sheet-flows", Choice, FLOWS_DIR, title, advice).items(items))
}

/// S6：コンテキストによって意味が違う用語。
fn terms_with_meanings(spec: &Spec) -> Option<DecisionPoint> {
    let glossary = spec.glossary.as_ref()?;
    let terms: Vec<_> = glossary.value.terms.iter().filter(|t| t.meanings.len() >= 2).collect();
    let place = format!("term-{}", terms.first()?.term);
    let title = format!("{} 語は、コンテキストによって意味が違います。この区別でよいですか。", terms.len());
    let advice = "用語ごとに、コンテキストによる違いが業務の実態どおりかを見る（ここには意味の最初の 1 文だけを並べる。全文は詳細の「業務の用語」の表）。気になる用語だけ読めばよい。";
    let counts: Vec<String> = terms.iter().map(|t| format!("「{}」（{} つ）", t.term, t.meanings.len())).collect();
    let items = terms.iter().map(|term| {
        let meanings = term.meanings.iter().map(|m| format!("{}：{}", context_label(spec, &m.context), first_sentence(&m.definition)));
        DecisionItem::new(format!("「{}」", term.term), meanings.collect::<Vec<_>>().join("\n"))
    });
    let point = DecisionPoint::new("S6", &place, Choice, &glossary.path, title, advice).evidence("用語", counts.join("・"));
    Some(point.items(items.collect()))
}

/// S8：システムの名前・目的・作る背景が書いてない。
fn missing_purpose(map: &ContextMap) -> Option<DecisionPoint> {
    let parts = [
        (&map.name, "名前", "名前（name：図や資料でこのシステムを呼ぶ名前）"),
        (&map.purpose, "目的", "目的（purpose：何のためのシステムか）"),
        (&map.background, "作る背景", "背景（background：なぜ作るのか。困りごと・きっかけ・作らないと何が起きるか）"),
    ];
    let missing: Vec<_> = parts.into_iter().filter(|(text, _, _)| text.trim().is_empty()).collect();
    let words: Vec<&str> = missing.iter().map(|(_, word, _)| *word).collect();
    let words = match words.split_last()? {
        (last, []) => last.to_string(),
        (last, before) => format!("{}と、{last}", before.join("・")),
    };
    let title = format!("このシステムの{words}が、仕様に書かれていません。書かずに進めてよいですか。");
    let advice = "context-map.yaml に書く。name は図や資料で呼ぶ名前（フォルダーやリポジトリの名前ではなく、業務で呼ぶ名前）、purpose は 1 文、background は、なぜ作るのか（どんな困りごとか、何がきっかけか、作らないと何が起きるか）。AI が推測で埋めず、作ることを決めた人に聞く。";
    let explained: Vec<&str> = missing.iter().map(|(_, _, explained)| *explained).collect();
    let point = DecisionPoint::new("S8", "cm-why", Outside, "context-map.yaml の name・purpose・background", title, advice);
    Some(point.evidence("書かれていない欄", explained.join("\n")))
}

/// S9：外部に公開しているものが書いてない。
fn no_public_contracts(map: &ContextMap) -> Option<DecisionPoint> {
    let title = "このシステムが、外部に何を公開しているか（公開契約）が書かれていません。書かずに進めてよいですか。".to_string();
    let advice = "context-map.yaml の public_contracts に、外の人やプログラムが使うもの（コマンド・API・設定ファイル・イベントなど）を書く。何も公開していなければ、空の一覧（[]）を書く。";
    let point = || DecisionPoint::new("S9", "sec-public", Outside, "context-map.yaml の public_contracts", title, advice);
    map.public_contracts.is_none().then(point)
}

/// S7：コンテキストの分け方と、関係の向き。コンテキストがあれば、いつも問う。
fn context_boundaries(spec: &Spec, document: &Document<ContextMap>) -> Option<DecisionPoint> {
    let ContextMap { contexts, relations, .. } = &document.value;
    if contexts.is_empty() {
        return None;
    }
    let title = format!(
        "業務を {} つのコンテキストに分け、コンテキストどうしの関係を {} 件にしています。このコンテキストの分け方と関係の向きは、業務の実態どおりですか。",
        contexts.len(),
        relations.len()
    );
    let advice = "コンテキストごとに、そこだけで使う用語と規則があるかを見る（同じ用語を別の意味で使う所が、コンテキストの境界になる）。関係の矢印は値を渡す向き。sdh コマンドは、コードがこの関係の向きにしか依存しないかを検査するが、コンテキストの分け方と向きそのものが正しいかは、人が決める。";
    let names: Vec<String> = contexts.iter().map(|c| context_label(spec, &c.name)).collect();
    let arrow = |r: &Relation| {
        let reason = if r.rationale.trim().is_empty() { String::new() } else { format!("（理由：{}）", first_sentence(&r.rationale)) };
        format!("{}：{} → {}{reason}", r.id, context_label(spec, &r.upstream), context_label(spec, &r.downstream))
    };
    let mut point = DecisionPoint::new("S7", "sheet-summary", Outside, "spec/strategic/context-map.yaml", title, advice)
        .evidence("コンテキスト", names.join("・"))
        .evidence("関係（値を渡す向き）", relations.iter().map(arrow).collect::<Vec<_>>().join("\n"));
    point.evidence.extend(mutual_relations(spec, document));
    Some(point.materials(vec![Material::ContextMap]))
}

/// 両方向の関係と、その理由を読む場所。両方向の組では、どちらの向きの参照も境界の違反にならないので、理由を確認してもらう。
fn mutual_relations(spec: &Spec, document: &Document<ContextMap>) -> Vec<(String, String)> {
    let relations = &document.value.relations;
    let is_mutual = |a: &Relation| relations.iter().any(|b| b.upstream == a.downstream && b.downstream == a.upstream);
    let forward = relations.iter().filter(|r| r.upstream < r.downstream && is_mutual(r));
    let pairs: BTreeSet<String> = forward.map(|r| format!("{} ⇄ {}", context_label(spec, &r.upstream), context_label(spec, &r.downstream))).collect();
    if pairs.is_empty() {
        return vec![];
    }
    let mut evidence = vec![];
    let text = std::str::from_utf8(&document.content).unwrap_or_default();
    let unexplained = relations.iter().filter(|r| is_mutual(r) && r.rationale.trim().is_empty());
    let comments = unexplained.map(|r| (r, comment_above_id(text, &r.id))).filter(|(_, comment)| !comment.is_empty());
    let comments: Vec<String> = comments.map(|(r, comment)| format!("{}：{}", r.id, shortened(&comment, 200))).collect();
    if !comments.is_empty() {
        evidence.push(("両方向の関係の、原文のコメント（関係の直前に書かれたもの）".to_string(), comments.join("\n")));
    }
    let where_to_read = if relations.iter().all(|r| r.rationale.trim().is_empty()) {
        "関係の理由（rationale）が書かれていないので、原文のコメントか書いた人に、そうする理由を確認する"
    } else {
        "上の関係の理由で、そうする訳を確認する"
    };
    let name = format!(
        "両方向の関係（この組では、どちらの向きの参照も認めるので、この 2 つのあいだの参照は、境界の違反（CONTEXT-BOUNDARY）として報告されない。{where_to_read}）"
    );
    evidence.push((name, pairs.into_iter().collect::<Vec<_>>().join("・")));
    evidence
}

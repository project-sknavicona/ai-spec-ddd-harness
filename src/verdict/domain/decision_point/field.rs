//! 検査範囲の要判断事項：対応の漏れ・検査対象外・外部の契約と環境契約の書き漏れ（F1〜F11）。

use std::collections::{BTreeMap, BTreeSet};

use super::DecisionKind::{Choice, Criterion, Outside, Unobserved};
use super::wording::{context_label, first_sentence, sentences};
use super::{DecisionItem, DecisionPoint, Material};
use crate::specification::domain::comments::comments_at;
use crate::specification::domain::document::Document;
use crate::specification::domain::field::{CodeContext, Field, FieldCode, OutOfField};
use crate::specification::domain::spec::Spec;
use crate::specification::domain::vocabulary::READ_BY_VISUAL;
use crate::verdict::domain::input::VisualFileCount;

/// 検査対象外の 1 件の長さの目安（字）。超えると、別のルールが入っていないかを問う。
const LONGEST_OUT_OF_FIELD: usize = 200;

/// visual_files は、目視のファイルごとの件数。
pub fn field_points(spec: &Spec, visual_files: &[VisualFileCount]) -> Vec<DecisionPoint> {
    let Some(document) = &spec.field else { return vec![] };
    let field = &document.value;
    let none = FieldCode::default();
    let code = field.code.as_ref().unwrap_or(&none);
    let mut points = unassigned_folders(code);
    points.extend(unmatched_contexts(field, &code.contexts));
    points.extend(unusual_places(spec, document, &code.contexts));
    points.extend(read_by_visual(code, visual_files));
    points.extend(no_builtin_laws(field));
    points.extend(out_of_field(&field.out_of_field));
    points.extend(long_out_of_field(&field.out_of_field));
    points.extend(external_contracts(spec, field));
    points.extend(environment_contracts(field));
    points
}

fn top_folder(pattern: &str) -> &str {
    pattern.split('/').next().unwrap_or("")
}

/// F1：含めたフォルダーに、コンテキストへの割り当てが無い。
fn unassigned_folders(code: &FieldCode) -> Vec<DecisionPoint> {
    let assigned: BTreeSet<&str> = code.contexts.iter().map(|c| top_folder(&c.r#match)).collect();
    let any_folder = assigned.iter().any(|top| top.contains('*'));
    let is_assigned = |pattern: &str| {
        // 最上位が * の範囲は、フォルダーの名前では比較できない。割り当てが 1 つでもあれば、割り当て済みとみなす
        any_folder || assigned.contains(top_folder(pattern)) || (top_folder(pattern).contains('*') && !assigned.is_empty())
    };
    let folders = code.include.iter().filter(|pattern| !is_assigned(pattern));
    let point = |pattern: &String| {
        let title = format!("検査の対象に含めたフォルダー `{pattern}` は、どのコンテキストにも割り当てていないので、未観測になります。");
        let advice = "意図どおりなら、検査対象外（out_of_field）に理由を書く。sdh コマンドに検査させるなら、コンテキストへの割り当て（code.contexts）を追加する。";
        DecisionPoint::new("F1", "field-scope", Unobserved, "code.include", title, advice).evidence("含める", pattern).evidence("対応", "なし")
    };
    folders.map(point).collect()
}

/// F2：検査するコンテキストと、フォルダーを割り当てたコンテキストが合わない。
fn unmatched_contexts(field: &Field, assigned: &[CodeContext]) -> Vec<DecisionPoint> {
    let point = |context: &str, source: &str, title: String, advice: &str| {
        DecisionPoint::new("F2", &format!("field-row-{context}"), Unobserved, source, title, advice).evidence("コンテキスト", context)
    };
    let without_folder = field.contexts.iter().filter(|c| !assigned.iter().any(|a| a.context == **c)).map(|context| {
        let title = format!("コンテキスト `{context}` に割り当てたフォルダーがありません。このコンテキストのコードは検査されません。");
        point(context, "contexts", title, "コードがまだ無いなら、このままでよい。あるなら、フォルダーを割り当てる。")
    });
    let unlisted: BTreeSet<&String> = assigned.iter().map(|a| &a.context).filter(|c| !field.contexts.contains(c)).collect();
    let unlisted = unlisted.into_iter().map(|context| {
        let title = format!("フォルダーを割り当てたコンテキスト `{context}` が、検査するコンテキスト（contexts）に入っていません。");
        point(context, "code.contexts", title, "検査するなら contexts に追加する。検査しないなら割り当てを削除する。")
    });
    without_folder.chain(unlisted).collect()
}

/// 割り当ての場所の形。コンテキストと層の名前と同じフォルダーを、印に置き換える。
fn place_shape(assigned: &CodeContext) -> String {
    let part = |folder| match folder {
        name if name == assigned.context => "{コンテキスト}",
        name if name == assigned.layer => "{層}",
        other => other,
    };
    assigned.r#match.split('/').map(part).collect::<Vec<_>>().join("/")
}

/// F3：割り当ての場所の形が、過半数の形と違う。
fn unusual_places(spec: &Spec, document: &Document<Field>, assigned: &[CodeContext]) -> Vec<DecisionPoint> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    assigned.iter().for_each(|a| *counts.entry(place_shape(a)).or_default() += 1);
    let Some((usual, count)) = counts.into_iter().max_by_key(|(_, count)| *count) else { return vec![] };
    if assigned.len() < 3 || count * 2 <= assigned.len() {
        return vec![];
    }
    let point = |(i, a): (usize, &CodeContext)| {
        let CodeContext { r#match: place, context, layer } = a;
        let title = format!(
            "`{place}` は、ほかの割り当て（`{usual}`）と保存場所の形が違います。この下のコードは、{} の {layer} 層のコードとして検査されます。",
            context_label(spec, context)
        );
        let written = comments_on_assignment(document, i);
        let advice = if written.is_empty() {
            "意図した保存場所なら、このままでよい。"
        } else {
            "保存場所の理由が書いてある。理由が、この保存場所にする理由として正しいかを見る。"
        };
        let mut point = DecisionPoint::new("F3", &format!("field-map-{}", i + 1), Choice, "code.contexts", title, advice)
            .evidence("この対応", format!("{place} → {context} / {layer}"))
            .evidence("ほかの形", format!("{usual}（{count} 件）"));
        if !written.is_empty() {
            point = point.evidence("書いてある理由", written.join(" "));
        }
        point
    };
    assigned.iter().enumerate().filter(|(_, a)| place_shape(a) != usual).map(point).collect()
}

/// field.yaml の i 番目の割り当てに書いたコメント。
fn comments_on_assignment(document: &Document<Field>, i: usize) -> Vec<String> {
    let tree = document.tree();
    let line = tree.as_ref().and_then(|top| Some(top.get("code")?.get("contexts")?.content.get(i)?.line));
    line.map_or(vec![], |line| comments_at(&document.text(), line))
}

/// F4：コード解析で読めず、AI の目視で読む言語。
fn read_by_visual(code: &FieldCode, visual_files: &[VisualFileCount]) -> Option<DecisionPoint> {
    let readers: Vec<_> = code.readers.iter().filter(|r| r.by == READ_BY_VISUAL).collect();
    let place = format!("field-reader-{}", readers.first()?.lang);
    let title = format!("{} つの言語は、sdh コマンドが解析できないので、AI が読みます（目視）。", readers.len());
    let advice = "全部を照らす必要はない。目視の結果のページで、記録の多いファイルから 1 件、自分がよく知る元のファイルから 1 件を選び、記録を 2〜3 行、元のファイル（出典の行）と照らす。合っていれば、AI に読ませてよい。";
    let mut files: Vec<String> = visual_files.iter().map(|f| format!("{}（記録 {} 件）", f.path, f.entries)).collect();
    files.sort();
    if files.is_empty() {
        files.push("まだありません（.sdh/visual/ に無い）".into());
    }
    let items = readers.iter().map(|r| DecisionItem::new(&r.lang, format!("対象のファイル（拡張子・名前）：{}", r.extensions.join("・"))));
    let mut point = DecisionPoint::new("F4", &place, Unobserved, "code.readers", title, advice);
    point.evidence = files.into_iter().map(|file| ("目視の結果".to_string(), file)).collect();
    Some(point.items(items.collect()).materials(vec![Material::VisualResults]))
}

/// F5：組み込みの法則を使わない。
fn no_builtin_laws(field: &Field) -> Option<DecisionPoint> {
    if field.laws.iter().any(|law| law.starts_with("builtin/")) {
        return None;
    }
    let laws = if field.laws.is_empty() { "なし".to_string() } else { field.laws.join(", ") };
    let title = "組み込みの法則（builtin/*）を使いません。".to_string();
    let advice = "使わない理由を書く。理由が無ければ builtin/* を追加する。";
    Some(DecisionPoint::new("F5", "field-laws", Criterion, "laws", title, advice).evidence("laws", laws))
}

/// F6：検査対象外。長いものは、書き出しだけを出し、F7 で全文を問う。
fn out_of_field(all: &[OutOfField]) -> Option<DecisionPoint> {
    if all.is_empty() {
        return None;
    }
    let item = |(i, o): (usize, &OutOfField)| match o.item.chars().count() {
        length if length > LONGEST_OUT_OF_FIELD => DecisionItem::new(
            format!("{}（{length} 字。長すぎるので、別の項目「検査対象外の {} 件目」で問う）", first_sentence(&o.item), i + 1),
            format!("代わりの確認方法：{}", first_sentence(&o.reason)),
        ),
        _ => DecisionItem::new(&o.item, format!("代わりの確認方法：{}", o.reason)),
    };
    let title = format!("次の {} 件は、sdh コマンドが検査しません。検査しないまま進めてよいですか。", all.len());
    let advice = "それぞれに、代わりにどこで確認するかが書かれているか、その確認方法で足りるかを見る（全文は詳細の表）。";
    Some(DecisionPoint::new("F6", "field-out", Unobserved, "out_of_field", title, advice).items(all.iter().enumerate().map(item).collect()))
}

/// F7：検査対象外の説明が長い。
fn long_out_of_field(all: &[OutOfField]) -> Vec<DecisionPoint> {
    let numbered = (1..).zip(all).map(|(number, o)| (number, o.item.chars().count(), &o.item));
    let point = |(number, length, item): (usize, usize, &String)| {
        let title = format!("検査対象外の {number} 件目は {length} 字あります。検査しないものの説明のほかに、別のルールが入っていませんか。");
        let advice = "検査対象外には、何を・なぜ検査しないか・どこで確認するかだけを書く。ほかのルール（手順や条件）は、設計判断の記録（ADR）か機能仕様に移す。";
        DecisionPoint::new("F7", &format!("field-out-{number}"), Unobserved, "out_of_field", title, advice)
            .evidence("本文（全文）", sentences(item).join("\n"))
    };
    numbered.filter(|(_, length, _)| *length > LONGEST_OUT_OF_FIELD).map(point).collect()
}

/// F8：使っている外部の契約が書いてない。F9：契約を使うコンテキストが書いてない。
fn external_contracts(spec: &Spec, field: &Field) -> Option<DecisionPoint> {
    const SOURCE: &str = "field.yaml の external_contracts";
    let Some(contracts) = &field.external_contracts else {
        let has_external = spec.context_map.iter().flat_map(|m| &m.value.contexts).any(|c| c.external.is_some());
        let title = "このシステムが、外部のどの公開契約（API など）を使っているかが書かれていません。書かずに進めてよいですか。".to_string();
        let advice = "field.yaml の external_contracts に、使っている外部の API・サービス・OS の機能と、使う操作を書く。何も使っていなければ、空の一覧（[]）を書く。";
        return (!has_external).then(|| DecisionPoint::new("F8", "field-uses", Outside, SOURCE, title, advice));
    };
    let unused = contracts.iter().filter(|c| c.contexts.is_empty());
    let items: Vec<DecisionItem> = unused.map(|c| DecisionItem::new(&c.name, format!("提供元：{}", c.provider))).collect();
    if items.is_empty() {
        return None;
    }
    let title = format!("どのコンテキストが依存しているかを書いていない外部の公開契約が {} 件あります。書かずに進めてよいですか。", items.len());
    let advice = "field.yaml の external_contracts の contexts に、その契約を使うコンテキストを書く。";
    Some(DecisionPoint::new("F9", "field-uses", Unobserved, SOURCE, title, advice).items(items))
}

/// F10：前提にしている環境の挙動が書いてない。F11：成り立っているかを確認する手段が書いてない。
fn environment_contracts(field: &Field) -> Option<DecisionPoint> {
    const SOURCE: &str = "field.yaml の environment_contracts";
    const PLACE: &str = "field-environment";
    let Some(contracts) = &field.environment_contracts else {
        let title = "このシステムが、環境（OS・コマンド・通信・ビルドのツールなど）のどんな挙動を前提にしているかが書かれていません。書かずに進めてよいですか。".to_string();
        let advice = "field.yaml の environment_contracts に、前提にしている挙動・使う場面・崩れたときに起きること・確認する環境を書く。前提にしているものが無ければ、空の一覧（[]）を書く。";
        return Some(DecisionPoint::new("F10", PLACE, Outside, SOURCE, title, advice));
    };
    let unverified = contracts.iter().filter(|c| c.verify.is_none());
    let items: Vec<DecisionItem> = unverified.map(|c| DecisionItem::new(&c.id, format!("前提：{}", c.statement))).collect();
    if items.is_empty() {
        return None;
    }
    let title = format!("成り立っているかを確認する手段を書いていない環境契約が {} 件あります。書かずに進めてよいですか。", items.len());
    let advice = "環境契約の verify に、テスト（test）・手作業（manual）・実行時の通知（runtime）・バージョンの比較（version）のどれかを書く。確認する手段が無ければ、none と理由（reason）を書く。";
    Some(DecisionPoint::new("F11", PLACE, Unobserved, SOURCE, title, advice).items(items))
}

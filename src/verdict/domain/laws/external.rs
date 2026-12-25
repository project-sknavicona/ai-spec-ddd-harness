//! 外部のシステムとの約束の法則：EXTERNAL-SNAPSHOT・EXTERNAL-PUBLISHED・EXTERNAL-REFRESH。
//! コードと照合する EXTERNAL-ACL-FIELDS は [`external_fields`](super::external_fields) にある。
//! 外部のソースは観測できないので、相手の仕様書のコピーと、仕様に書いた前提を照合する。

use crate::specification::domain::context_map::{Context, ContextMap, External, ExternalUse};
use crate::specification::domain::position::Position;
use crate::specification::domain::published::PublishedEvent;
use crate::specification::domain::spec::Spec;
use crate::verdict::domain::finding::Finding;
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// 外部の仕様書のコピーのハッシュ値。
type SnapshotDigest = crate::specification::domain::published::SnapshotDigest;

/// 外部のシステム 1 つ。
pub(super) struct ExternalSystem<'a> {
    map: &'a ContextMap,
    pub(super) context: &'a Context,
    pub(super) promise: &'a External,
    /// コンテキストの位置
    pub(super) at: Position,
}

pub(super) fn externals(spec: &Spec) -> impl Iterator<Item = ExternalSystem<'_>> {
    spec.context_map.iter().flat_map(|doc| {
        doc.value.contexts.iter().filter_map(|context| {
            let promise = context.external.as_ref()?;
            let at = spec.positions.of_name("context", &context.name).cloned().unwrap_or_else(|| Position::file_only(&doc.path));
            Some(ExternalSystem { map: &doc.value, context, promise, at })
        })
    })
}

/// EXTERNAL-SNAPSHOT：コピーのハッシュ値が、仕様の前提（digest）と同じか。
pub fn snapshot(input: &JudgeInput) -> LawOutcome {
    const LAW: &str = "EXTERNAL-SNAPSHOT";
    let mut findings = vec![];
    for ExternalSystem { map, context, promise, at } in externals(&input.spec) {
        // 書いていない項目と、保存場所の誤りは、SPEC-SCHEMA が指摘する。保存場所の誤ったコピーは snapshots に入らない
        let Some(copy) = input.spec.snapshots.get(&promise.snapshot).filter(|_| !promise.digest.is_empty()) else { continue };
        let what = format!("外部 {}（{}）のコピー {}", context.name, promise.provider, promise.snapshot);
        let Some(actual) = &copy.digest else {
            let question = "相手の仕様書を取得して、この場所に置きますか。保存場所を変えたなら、snapshot を直しますか";
            findings.push(Finding::error(LAW, format!("{what} がありません"), question).at([at]));
            continue;
        };
        if is_as_promised(actual, promise) {
            continue;
        }
        let message = format!(
            "{what} が、仕様が前提にしているものと違います（仕様：バージョン {}・{}、コピー：{}）",
            promise.version,
            promise.digest,
            actual.as_str()
        );
        let question = format!(
            "相手の約束の何が変わりましたか。変わった所を確認し、context-map.yaml の version・uses・digest を直しますか。{}",
            affected_by(map, &context.name)
        );
        findings.push(Finding::error(LAW, message, question).at([at.to_string(), promise.snapshot.clone()]));
    }
    LawOutcome { findings, ..Default::default() }
}

/// 今のコピーが、仕様の前提と同じか。
fn is_as_promised(actual: &SnapshotDigest, promise: &External) -> bool {
    actual.as_str() == promise.digest
}

/// 外部の変更の影響を調べる方法。影響は、その外部を上流にする関係の先に及ぶ。
fn affected_by(map: &ContextMap, external: &str) -> String {
    let commands: Vec<String> = map.relations.iter().filter(|r| r.upstream == external).map(|r| format!("sdh impact {}", r.id)).collect();
    if commands.is_empty() {
        "この外部を上流にする関係がありません。影響する範囲は、人が確認してください".into()
    } else {
        format!("影響する範囲は {} で分かります", commands.join("・"))
    }
}

/// EXTERNAL-PUBLISHED：コピーがほかの案件の model.yaml のとき、使う操作（uses）が、相手の公開するイベントと合うか。
pub fn published(input: &JudgeInput) -> LawOutcome {
    let mut findings = vec![];
    for ExternalSystem { context, promise, at, .. } in externals(&input.spec) {
        let Some(events) = input.spec.events_in_snapshot(&promise.snapshot) else { continue };
        for (message, question) in promise.uses.iter().flat_map(|used| mismatches(used, events)) {
            let message = format!("外部 {} の {message}", context.name);
            findings.push(Finding::error("EXTERNAL-PUBLISHED", message, question).at([at.to_string(), promise.snapshot.clone()]));
        }
    }
    LawOutcome { findings, ..Default::default() }
}

/// 使う操作 1 つと、公開するイベントの違い。メッセージの `外部 <名前> の ` の後と、問いの組で返す。
fn mismatches(used: &ExternalUse, events: &[PublishedEvent]) -> Vec<(String, &'static str)> {
    let names = |events: &[&PublishedEvent]| events.iter().map(|e| e.qualified_name()).collect::<Vec<_>>().join("・");
    let found: Vec<&PublishedEvent> = events.iter().filter(|e| e.name == used.name || e.qualified_name() == used.name).collect();
    let event = match found.as_slice() {
        [event] => event,
        [] => {
            let known = if events.is_empty() { "なし".to_string() } else { names(&events.iter().collect::<Vec<_>>()) };
            let message = format!("{} は、相手の公開するイベントにありません（公開しているのは {known}）", used.name);
            return vec![(message, "相手が公開をやめたか、名前を変えましたか。使う先を直しますか")];
        }
        many => {
            let message = format!("{} に当たるイベントが、相手の公開するイベントに複数あります（{}）", used.name, names(many));
            return vec![(message, "どのイベントを使いますか。name を「コンテキスト.名前」の形で書きますか")];
        }
    };
    let name = event.qualified_name();
    let mut out = vec![];
    if let Some(version) = used.version.filter(|v| *v != event.version) {
        out.push((
            format!("{name} のバージョンが、前提の {version} から {} に変わっています", event.version),
            "相手の変更の内容を確認しましたか。使う項目に影響が無ければ、uses の version を上げますか",
        ));
    }
    for field in &used.fields {
        match event.fields.iter().find(|(known, _)| *known == field.name) {
            None => out.push((
                format!("{name} の項目 {} は、相手の公開するイベントにありません", field.name),
                "相手が項目を削除したか、名前を変えましたか。翻訳する層と uses を直しますか",
            )),
            Some((_, actual)) if *actual != field.r#type => out.push((
                format!("{name} の項目 {} の型が、前提の {} ではなく {actual} です", field.name, field.r#type),
                "相手が型を変えましたか。翻訳する層と uses を直しますか",
            )),
            Some(_) => {}
        }
    }
    out
}

/// EXTERNAL-REFRESH：外部のコピーを更新する手段（取得元と、更新するワークフロー）があるか。
pub fn refresh(input: &JudgeInput) -> LawOutcome {
    const LAW: &str = "EXTERNAL-REFRESH";
    let (with_source, without_source): (Vec<_>, Vec<_>) = externals(&input.spec).partition(|e| !e.promise.source.is_empty());
    let mut findings: Vec<Finding> = without_source
        .iter()
        .map(|e| {
            let message =
                format!("外部 {} に、コピーの取得元（source）がありません。コピーが自動で取り直されず、相手の変更に気づけません", e.context.name);
            let question =
                "相手の仕様書の取得元（URL）を source に書きますか。人が手で取り直すと決めたなら、その理由で受け容れますか（sdh accept）";
            Finding::warning(LAW, message, question).at([&e.at])
        })
        .collect();
    if let Some(first) = with_source.first().filter(|_| input.spec.refresh_workflow.is_none()) {
        let message = "外部のコピーを取り直すワークフローがありません（.github/workflows/ の中に、sdh external list を呼ぶものが無い）。コピーが取り直されず、相手の変更に気づけません";
        let question = "templates/github/sdh-external.yml を .github/workflows/ にコピーしますか。ほかの CI で取り直すなら、その理由で受け容れますか（sdh accept）";
        findings.push(Finding { degree: with_source.len() as f64, ..Finding::warning(LAW, message.into(), question).at([&first.at]) });
    }
    LawOutcome { findings, ..Default::default() }
}

//! EXTERNAL-ACL-FIELDS：外部のシステムとの約束の項目（uses の fields）を、翻訳する層の型（uses の type）が持っているか。
//! 項目の型（string・integer など）は、言語ごとに名前が違うので比べない。

use super::external::{ExternalSystem, externals};
use crate::observation::domain::fact::Fact;
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::context_map::ExternalUse;
use crate::specification::domain::position::Position;
use crate::verdict::domain::finding::{Finding, Gap};
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

const LAW: &str = "EXTERNAL-ACL-FIELDS";

pub fn check(input: &JudgeInput) -> LawOutcome {
    let mut out = LawOutcome::default();
    for ExternalSystem { context, promise, at, .. } in externals(&input.spec) {
        for used in promise.uses.iter().filter(|u| !u.r#type.is_empty() && !u.fields.is_empty()) {
            let promised = PromisedFields { external: &context.name, used, at: &at };
            let types: Vec<&Fact> = with_predicate(input, "declares_type").filter(|f| f.text("name") == used.r#type).collect();
            if types.is_empty() {
                out.findings.push(promised.type_not_found());
            }
            for declared in types {
                promised.compare(input, declared, &mut out);
            }
        }
    }
    out
}

fn with_predicate<'a>(input: &'a JudgeInput, predicate: &'a str) -> impl Iterator<Item = &'a Fact> {
    input.observed.facts.iter().filter(move |f| f.predicate() == predicate)
}

/// 外部の操作 1 つの、約束の項目。
struct PromisedFields<'a> {
    external: &'a str,
    used: &'a ExternalUse,
    /// 外部のコンテキストの位置
    at: &'a Position,
}

impl PromisedFields<'_> {
    /// 型が見つからないことの警告。未観測にすると、型の名前を変えたときに、照合していないことに気づけない。
    fn type_not_found(&self) -> Finding {
        let PromisedFields { external, used, at } = self;
        let message = format!("外部 {external} の {} の項目をやり取りする型 {} が、検査範囲のコードに見つかりません。項目を照合していません", used.name, used.r#type);
        let question = "型をまだ書いていませんか。型の名前を変えたなら、uses の type を直しますか。コード解析で読めない言語なら、受け容れますか（sdh accept）";
        Finding { gap: Gap::Inner, ..Finding::warning(LAW, message, question).at([at]) }
    }

    /// 約束の項目と、コードの型 declared の項目を照合する。
    fn compare(&self, input: &JudgeInput, declared: &Fact, out: &mut LawOutcome) {
        let PromisedFields { external, used, at } = self;
        let (operation, type_name) = (&used.name, &used.r#type);
        let Some(record) = with_predicate(input, "declares_record").find(|f| f.subject() == declared.subject()) else {
            let what = format!("外部 {external} の {operation} の項目と、型 {type_name}（{}）の照合（{LAW}）", declared.source());
            let reason = "型の項目を読めない（項目を持つ形の型でないか、項目を読めない言語。項目を読めるのは Go・Java・TypeScript・Python・Rust）";
            out.unobserved.push(Unobserved::new(what, reason));
            return;
        };
        let in_code: Vec<(String, &Fact)> =
            with_predicate(input, "declares_field").filter(|f| f.subject() == declared.subject()).map(|f| (name_in_message(f), f)).collect();
        let promised: Vec<(String, &str)> = used.fields.iter().map(|f| (comparable(&f.name), f.name.as_str())).collect();
        let missing: Vec<&str> = promised.iter().filter(|(name, _)| !in_code.iter().any(|(known, _)| known == name)).map(|(_, written)| *written).collect();
        if !missing.is_empty() {
            let message = format!("外部 {external} の {operation} の項目 {} を、翻訳する層の型 {type_name} が持っていません", missing.join("・"));
            let question = "型に項目を追加しますか。相手の約束から項目が消えたなら、context-map.yaml の uses を直しますか";
            let finding = Finding::error(LAW, message, question).at([at.to_string(), record.source().to_string()]);
            let facts = vec![declared.id().clone(), record.id().clone()];
            out.findings.push(Finding { gap: Gap::Inner, degree: missing.len() as f64, facts, ..finding });
        }
        for (_, field) in in_code.iter().filter(|(name, _)| !promised.iter().any(|(known, _)| known == name)) {
            let message = format!(
                "翻訳する層の型 {type_name} の項目 {} は、外部 {external} の {operation} の約束（uses の fields）にありません",
                field.text("name")
            );
            let question = "相手の約束にある項目なら、uses の fields に追加しますか。相手に無い値なら、この型から削除しますか";
            let finding = Finding::warning(LAW, message, question).at([field.source().to_string(), at.to_string()]);
            out.findings.push(Finding { gap: Gap::Inner, facts: vec![field.id().clone()], ..finding });
        }
    }
}

/// コードの項目の、照合に使う名前。送受信の名前（json のタグなど）があれば、それを使う。
fn name_in_message(field: &Fact) -> String {
    let sent = field.text("wire");
    comparable(if sent.is_empty() { field.text("name") } else { sent })
}

/// 名前を比べる形にする。大文字・小文字と、`_`・`-` の違いを無くす（order_id・orderId・OrderID は同じ）。
fn comparable(name: &str) -> String {
    name.chars().filter(|c| !matches!(c, '_' | '-')).flat_map(char::to_lowercase).collect()
}

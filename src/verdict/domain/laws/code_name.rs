//! 仕様とコードの名前の法則：MODEL-CODE-NAME・GLOSSARY-CODE-NAME。
//! 型の宣言が 1 つも無いコンテキストは、コードを書く前とみなし、指摘ではなく未観測にする。
//! 指摘にすると、コードを書く前の工程（戦術設計）の承認を通せなくなる。
//! 型の宣言があるコンテキストでも、機能仕様の確認が有効になるまでは、無い名前の指摘を保留する。

use std::collections::{BTreeMap, BTreeSet};

use crate::foundation::domain::path::match_path;
use crate::observation::domain::fact::{Fact, FactKind, Origin};
use crate::observation::domain::unobserved::Unobserved;
use crate::specification::domain::context_map::{Glossary, Term};
use crate::specification::domain::document::Document;
use crate::specification::domain::field::NamingRule;
use crate::specification::domain::position::Position;
use crate::specification::domain::vocabulary::LANG_NETCOBOL;
use crate::verdict::domain::deferred::MissingName;
use crate::verdict::domain::finding::{Finding, Gap};
use crate::verdict::domain::input::JudgeInput;
use crate::verdict::domain::law::LawOutcome;

/// コンテキスト 1 つのコードにある、型とプログラム。
#[derive(Default)]
struct DeclaredNames<'a> {
    /// コードのファイルかパッケージがある
    has_code: bool,
    /// 型のある言語のコードがある
    has_typed_code: bool,
    types: BTreeSet<&'a str>,
    /// プログラム（NetCOBOL）の言語と名前
    programs: Vec<(&'a str, &'a str)>,
}

impl DeclaredNames<'_> {
    fn is_empty(&self) -> bool {
        self.types.is_empty() && self.programs.is_empty()
    }

    fn has(&self, name: &str) -> bool {
        self.types.contains(name) || self.programs.iter().any(|(_, program)| *program == name)
    }

    /// 命名の決まりに当たるプログラムがあるか。大文字と小文字は区別しない。
    fn follows(&self, rule: &NamingRule) -> bool {
        let pattern = upper(&rule.program);
        self.programs.iter().any(|(lang, name)| *lang == rule.lang && match_path(&pattern, &upper(name)))
    }
}

/// 大文字にする。1 文字が 2 文字以上になるもの（ß など）は、変えない。
fn upper(text: &str) -> String {
    let single = |c: char| {
        let mut upper = c.to_uppercase();
        upper.next().filter(|_| upper.next().is_none()).unwrap_or(c)
    };
    text.chars().map(single).collect()
}

/// コンテキストごとの、コードにある型とプログラム。
fn declared_names(facts: &[Fact]) -> BTreeMap<&str, DeclaredNames<'_>> {
    let mut contexts: BTreeMap<&str, DeclaredNames> = BTreeMap::new();
    for fact in facts.iter().filter(|f| f.kind() == FactKind::Component && f.origin() != Origin::Spec) {
        if !matches!(fact.predicate(), "is_package" | "is_unit" | "declares_type" | "declares_program") {
            continue;
        }
        let code = contexts.entry(fact.text("context")).or_default();
        match fact.predicate() {
            "declares_type" => {
                code.types.insert(fact.text("name"));
            }
            "declares_program" => code.programs.push((fact.text("lang"), fact.text("name"))),
            _ => {
                code.has_code = true;
                code.has_typed_code |= fact.text("lang") != LANG_NETCOBOL;
            }
        }
    }
    contexts
}

/// 仕様の、コードと名前を合わせる要素。
struct NamedElement<'a> {
    /// メッセージに出す種類
    label: &'static str,
    /// 位置の表で使う種類
    kind: &'static str,
    name: &'a str,
}

impl NamedElement<'_> {
    /// この要素とプログラムの名前の対応を書いた決まりか。
    fn is_target_of(&self, rule: &NamingRule) -> bool {
        let target = if self.kind == "value_object" { &rule.value_object } else { &rule.aggregate };
        target == self.name && !rule.program.is_empty()
    }
}

/// MODEL-CODE-NAME：集約と値オブジェクトの名前が、同じコンテキストのコードの型（かプログラム）にあるか。
pub fn model(input: &JudgeInput) -> LawOutcome {
    const LAW: &str = "MODEL-CODE-NAME";
    let contexts = declared_names(&input.observed.facts);
    let rules: Vec<&NamingRule> = input.spec.field.iter().flat_map(|f| &f.value.code).flat_map(|code| &code.names).collect();
    let mut out = LawOutcome::default();
    for document in &input.spec.models {
        let context = document.value.context.as_str();
        let aggregates = document.value.aggregates.iter().map(|a| NamedElement { label: "集約", kind: "aggregate", name: &a.name });
        let values = document.value.value_objects.iter().map(|v| NamedElement { label: "値オブジェクト", kind: "value_object", name: &v.name });
        let elements: Vec<NamedElement> = aggregates.chain(values).collect();
        if elements.is_empty() {
            continue;
        }
        let code = contexts.get(context).filter(|code| code.has_code);
        let not_compared = match code {
            None => Some(format!("{context} のコードを解析できていない（検査範囲に無い、または読み方が未実装）")),
            Some(code) if code.is_empty() => Some(format!("{context} のコードに、型の宣言がまだ無い（型を書く前）")),
            Some(_) => None,
        };
        if let Some(reason) = not_compared {
            out.unobserved.push(Unobserved::new(format!("{context} の集約・値オブジェクトとコードの名前の照らし合わせ（{LAW}）"), reason));
        }
        let Some(code) = code.filter(|code| !code.is_empty()) else { continue };
        for element in elements.iter().filter(|e| !code.types.contains(e.name)) {
            let NamedElement { label, kind, name } = element;
            let mut own_rules = rules.iter().filter(|rule| element.is_target_of(rule)).peekable();
            if own_rules.peek().is_none() && !code.has_typed_code {
                let reason = "型の無い言語（NetCOBOL）の命名のルールが field.yaml の code.names に無い";
                out.unobserved.push(Unobserved::new(format!("{context} の{label} {name} とコードの名前の照らし合わせ（{LAW}）"), reason));
                continue;
            }
            if own_rules.any(|rule| code.follows(rule)) {
                continue;
            }
            let message = format!("{label} {name} に当たる型（またはプログラム）が、{context} のコードにありません");
            let question = format!("{name} はコードで別の名前になっていますか。仕様とコードのどちらの名前に一致させますか");
            let at = input.spec.position_of_name(kind, name, &document.path);
            out.add_missing_name(input, MissingName::Type, Finding { gap: Gap::Inner, ..Finding::error(LAW, message, question).at([at]) });
        }
    }
    out
}

/// GLOSSARY-CODE-NAME：用語の code_name と同じ名前の型（かプログラム）が、その用語を使うコンテキストのコードにあるか。
/// 集約と値オブジェクトの名前は MODEL-CODE-NAME が見るので、同じずれを 2 度出さないよう、ここでは見ない。
pub fn glossary(input: &JudgeInput) -> LawOutcome {
    const LAW: &str = "GLOSSARY-CODE-NAME";
    let Some(glossary) = &input.spec.glossary else { return LawOutcome::default() };
    let mut contexts = declared_names(&input.observed.facts);
    contexts.retain(|_, code| !code.is_empty());
    let models = || input.spec.models.iter().map(|m| &m.value);
    let aggregates = models().flat_map(|m| &m.aggregates).map(|a| a.name.as_str());
    let in_models: BTreeSet<&str> = aggregates.chain(models().flat_map(|m| &m.value_objects).map(|v| v.name.as_str())).collect();
    let mut out = LawOutcome::default();
    for Term { term, code_name, meanings } in &glossary.value.terms {
        if code_name.is_empty() || in_models.contains(code_name.as_str()) {
            continue;
        }
        let compared: Vec<&str> = if meanings.is_empty() {
            contexts.keys().copied().collect()
        } else {
            meanings.iter().map(|m| m.context.as_str()).filter(|c| contexts.contains_key(c)).collect()
        };
        if compared.is_empty() {
            let what = format!("言葉 {term} の code_name {code_name} とコードの名前の照らし合わせ（{LAW}）");
            let reason = "その言葉を使うコンテキストのコードに、型の宣言が無い（検査範囲に無い、または書く前）";
            out.unobserved.push(Unobserved::new(what, reason));
            continue;
        }
        if compared.iter().any(|context| contexts[context].has(code_name)) {
            continue;
        }
        let message = format!("言葉 {term} の code_name {code_name} に当たる型（またはプログラム）が、{} のコードにありません", compared.join("・"));
        let question = format!("{code_name} はコードで別の名前になっていますか。用語集とコードのどちらの名前に一致させますか");
        let at = position_of_code_name(glossary, code_name);
        out.add_missing_name(input, MissingName::Type, Finding { gap: Gap::Inner, ..Finding::error(LAW, message, question).at([at]) });
    }
    out
}

/// code_name を書いた最初の行。ほかの項目と同じ行にあれば見つからないので、ファイルだけの位置にする。
fn position_of_code_name(glossary: &Document<Glossary>, code_name: &str) -> Position {
    let text = String::from_utf8_lossy(&glossary.content);
    let is_here = |line: &str| {
        let value = line.trim_start().trim_start_matches("- ").strip_prefix("code_name:");
        value.is_some_and(|v| v.trim().trim_matches(['"', '\'']) == code_name)
    };
    let line = text.lines().position(is_here).map_or(0, |index| index + 1);
    Position::new(&glossary.path, line)
}

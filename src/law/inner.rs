//! 部品内のずれの法則（03）。コード解析の観測事実（コード）と、仕様の観測事実を並べて判定する。

use std::collections::{BTreeMap, BTreeSet};

use super::{Input, Law, Result, str_of, strength_of};
use crate::fact::{Fact, ORIGIN_SPEC};
use crate::report::{self, Finding, Unobserved};
use crate::signoff;
use crate::spec::NamingRule;
use crate::telescope::match_path;

// ---- LAYER-DIRECTION ----

pub(super) struct LayerDirection;

impl Law for LayerDirection {
    fn id(&self) -> &str {
        "LAYER-DIRECTION"
    }

    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        for f in input.facts {
            if f.kind != "relation"
                || f.predicate != "depends_on"
                || f.content.evidence.origin == ORIGIN_SPEC
            {
                continue;
            }
            let (from, to) = (str_of(f, "from_layer"), str_of(f, "to_layer"));
            if from != "domain" || to.is_empty() || to == "domain" {
                continue;
            }
            res.findings.push(Finding {
                law: "LAYER-DIRECTION".into(),
                gap: report::GAP_INNER.into(),
                severity: report::SEVERITY_ERROR.into(),
                degree: 1.0,
                strength: strength_of(&[f]),
                message: format!("ドメイン層の {} が、{} 層の {} に依存しています", f.subject, to, str_of(f, "target")),
                question: "ドメイン層がこのモジュールに依存する理由は何ですか。必要な操作をドメイン層のインターフェースとして置き、実装を外の層に移せますか".into(),
                facts: vec![f.id.clone()],
                trace: vec![f.content.evidence.source.clone()],
                ..Default::default()
            });
        }
        res
    }
}

// ---- CONTEXT-BOUNDARY ----

pub(super) struct ContextBoundary;

impl Law for ContextBoundary {
    fn id(&self) -> &str {
        "CONTEXT-BOUNDARY"
    }

    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let mut declared: BTreeSet<String> = BTreeSet::new(); // "下流→上流"
        if let Some(cm) = &input.spec.context_map {
            for r in &cm.value.relations {
                declared.insert(format!("{}→{}", r.downstream, r.upstream));
            }
        }
        for f in input.facts {
            if f.kind != "relation"
                || f.predicate != "depends_on"
                || f.content.evidence.origin == ORIGIN_SPEC
            {
                continue;
            }
            let (from, to) = (str_of(f, "from_context"), str_of(f, "to_context"));
            if from.is_empty()
                || to.is_empty()
                || from == to
                || declared.contains(&format!("{from}→{to}"))
            {
                continue;
            }
            res.findings.push(Finding {
                law: "CONTEXT-BOUNDARY".into(),
                gap: report::GAP_INNER.into(),
                severity: report::SEVERITY_ERROR.into(),
                degree: 1.0,
                strength: strength_of(&[f]),
                message: format!(
                    "{}（{}）が {}（{}）に依存していますが、{} から {} への関係が宣言されていません",
                    f.subject,
                    from,
                    str_of(f, "target"),
                    to,
                    from,
                    to
                ),
                question: format!("{from} が {to} を必要とする理由は何ですか。関係として宣言しますか、それとも既にある関係を通して受け取れますか"),
                facts: vec![f.id.clone()],
                trace: vec![f.content.evidence.source.clone()],
                ..Default::default()
            });
        }
        res
    }
}

// ---- MODEL-CODE-NAME ----

pub(super) struct ModelCodeName;

impl Law for ModelCodeName {
    fn id(&self) -> &str {
        "MODEL-CODE-NAME"
    }

    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let mut code_ctx: BTreeSet<&str> = BTreeSet::new(); // コードがあるコンテキスト
        let mut typed_ctx: BTreeSet<&str> = BTreeSet::new(); // 型のある言語のコードがあるコンテキスト
        let mut types: BTreeSet<String> = BTreeSet::new(); // "ctx:名前"
        let mut programs: Vec<&Fact> = vec![];
        for f in input.facts {
            if f.content.evidence.origin == ORIGIN_SPEC || f.kind != "component" {
                continue;
            }
            let ctx = str_of(f, "context");
            match f.predicate.as_str() {
                "is_package" | "is_unit" => {
                    code_ctx.insert(ctx);
                    if str_of(f, "lang") != "netcobol" {
                        typed_ctx.insert(ctx);
                    }
                }
                "declares_type" => {
                    types.insert(format!("{ctx}:{}", str_of(f, "name")));
                }
                "declares_program" => programs.push(f),
                _ => {}
            }
        }
        let rules: &[NamingRule] = match &input.spec.field {
            Some(fd) => match &fd.value.code {
                Some(c) => &c.names,
                None => &[],
            },
            None => &[],
        };
        // 命名の決まり（field.yaml の code.names）で、型の無い言語のプログラムに当たるものがあるかを見る。
        // 戻り値は（当たったか、決まりがあるか）。
        let by_rule = |ctx: &str, kind: &str, name: &str| -> (bool, bool) {
            let mut has_rule = false;
            for r in rules {
                let target = if kind == "値オブジェクト" {
                    &r.value_object
                } else {
                    &r.aggregate
                };
                if target != name || r.program.is_empty() {
                    continue;
                }
                has_rule = true;
                for p in &programs {
                    if str_of(p, "context") == ctx
                        && str_of(p, "lang") == r.lang
                        && match_path(&go_upper(&r.program), &go_upper(str_of(p, "name")))
                    {
                        return (true, true);
                    }
                }
            }
            (false, has_rule)
        };
        for m in &input.spec.models {
            let ctx = m.value.context.as_str();
            // （種類, 名前, 名前の位置のキー）
            let mut elems: Vec<(&str, &str, String)> = vec![];
            for a in &m.value.aggregates {
                elems.push(("集約", &a.name, format!("aggregate:{}", a.name)));
            }
            for vo in &m.value.value_objects {
                elems.push((
                    "値オブジェクト",
                    &vo.name,
                    format!("value_object:{}", vo.name),
                ));
            }
            if elems.is_empty() {
                continue;
            }
            if !code_ctx.contains(ctx) {
                res.unobserved.push(Unobserved {
                    what: format!("{ctx} の集約・値オブジェクトとコードの名前の照らし合わせ（MODEL-CODE-NAME）"),
                    reason: format!("{ctx} のコードを解析できていない（検査範囲に無い、または読み方が未実装）"),
                });
                continue;
            }
            // 型の宣言もプログラムも 1 つも無いコードは、書く前の骨組み（クレートの lib.rs、Go の doc.go など）とみなす。
            // ここで誤りにすると、コードを書けるのは機能仕様の承認の後なのに、その前の戦術設計の承認が通らなくなる。
            let prefix = format!("{ctx}:");
            if !types.iter().any(|t| t.starts_with(&prefix)) && !programs.iter().any(|p| str_of(p, "context") == ctx) {
                res.unobserved.push(Unobserved {
                    what: format!("{ctx} の集約・値オブジェクトとコードの名前の照らし合わせ（MODEL-CODE-NAME）"),
                    reason: format!("{ctx} のコードに、型の宣言がまだ無い（型を書く前）"),
                });
                continue;
            }
            for (kind, name, name_key) in &elems {
                if types.contains(&format!("{ctx}:{name}")) {
                    continue;
                }
                let (matched, has_rule) = by_rule(ctx, kind, name);
                if matched {
                    continue;
                }
                if !typed_ctx.contains(ctx) && !has_rule {
                    res.unobserved.push(Unobserved {
                        what: format!("{ctx} の{kind} {name} とコードの名前の照らし合わせ（MODEL-CODE-NAME）"),
                        reason: "型の無い言語（NetCOBOL）の命名のルールが field.yaml の code.names に無い".into(),
                    });
                    continue;
                }
                let p = match input.spec.name_pos.get(&format!("{name_key}@{}", m.path)) {
                    Some(pos) => pos.to_string(),
                    None => m.path.clone(),
                };
                res.findings.push(Finding {
                    law: "MODEL-CODE-NAME".into(),
                    gap: report::GAP_INNER.into(),
                    severity: report::SEVERITY_ERROR.into(),
                    degree: 1.0,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: format!("{kind} {name} に当たる型（またはプログラム）が、{ctx} のコードにありません"),
                    question: format!("{name} はコードで別の名前になっていますか。仕様とコードのどちらの名前に一致させますか"),
                    trace: vec![p],
                    ..Default::default()
                });
            }
        }
        res
    }
}

// ---- CARRIES-TYPE ----

pub(super) struct CarriesType;

impl Law for CarriesType {
    fn id(&self) -> &str {
        "CARRIES-TYPE"
    }

    /// 別のコンテキストのドメイン層の型を使っているとき、その 2 つの間の関係（下流 → 上流）の carries に、その型の名前があるかを見る。
    /// 関係そのものが無い依存は CONTEXT-BOUNDARY が指摘するので、ここでは見ない。
    /// 型の参照を読めるのは Go のコード解析だけ。ほかの言語のコードがあれば、その分を未観測にする。
    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        // "下流→上流" → 運ぶ値の名前
        let mut carries: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        if let Some(cm) = &input.spec.context_map {
            for r in &cm.value.relations {
                let e = carries.entry(format!("{}→{}", r.downstream, r.upstream)).or_default();
                e.extend(r.carries.iter().map(|c| c.as_str()));
            }
        }
        let mut other_langs: BTreeSet<&str> = BTreeSet::new();
        for f in input.facts {
            if f.content.evidence.origin == ORIGIN_SPEC {
                continue;
            }
            if f.kind == "component" && f.predicate == "is_unit" {
                other_langs.insert(str_of(f, "lang"));
            }
            if f.kind != "relation" || f.predicate != "uses_type" {
                continue;
            }
            let (from, to) = (str_of(f, "from_context"), str_of(f, "to_context"));
            // 運ぶ値は、上流のドメイン層の型（値オブジェクトなど）。上流のサービス（application 層の型）を呼ぶことは値を運ぶことではないので、
            // ここでは見ない（層ごとに禁じたいときは laws.yaml の object の layer で書く）
            if from.is_empty() || to.is_empty() || from == to || str_of(f, "to_layer") != "domain" {
                continue;
            }
            let ty = str_of(f, "type");
            let Some(cs) = carries.get(&format!("{from}→{to}")) else { continue };
            if cs.contains(ty) {
                continue;
            }
            res.findings.push(Finding {
                law: "CARRIES-TYPE".into(),
                gap: report::GAP_INNER.into(),
                severity: report::SEVERITY_ERROR.into(),
                degree: 1.0,
                strength: strength_of(&[f]),
                message: format!(
                    "{}（{}）が {}（{}）の型 {} を使っていますが、{} から {} への関係の運ぶ値（carries）に {} がありません",
                    f.subject,
                    from,
                    str_of(f, "target"),
                    to,
                    ty,
                    from,
                    to,
                    ty
                ),
                question: format!("{ty} は {to} から {from} へ渡す値ですか。渡すなら関係の carries に追加しますか。渡さないなら、{from} の型に変換して受け取れますか"),
                facts: vec![f.id.clone()],
                trace: vec![f.content.evidence.source.clone()],
                ..Default::default()
            });
        }
        if !carries.is_empty() && !other_langs.is_empty() {
            res.unobserved.push(Unobserved {
                what: format!("{} のコードの型の参照（CARRIES-TYPE）", other_langs.into_iter().collect::<Vec<_>>().join("・")),
                reason: "型の参照を読めるのは Go のコード解析だけ".into(),
            });
        }
        res
    }
}

// ---- GLOSSARY-CODE-NAME ----

pub(super) struct GlossaryCodeName;

impl Law for GlossaryCodeName {
    fn id(&self) -> &str {
        "GLOSSARY-CODE-NAME"
    }

    /// 用語集の code_name ごとに、その言葉の意味を書いたコンテキスト（無ければ全部）のコードに、同じ名前の型（またはプログラム）があるかを見る。
    /// コンテキストのコードに型の宣言が 1 つも無いとき（書く前の骨組み・検査範囲に無い）は、未観測にする（MODEL-CODE-NAME と同じ）。
    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let Some(g) = &input.spec.glossary else { return res };
        let mut names: BTreeSet<String> = BTreeSet::new(); // "ctx:名前"
        let mut declared_ctx: BTreeSet<&str> = BTreeSet::new();
        for f in input.facts {
            if f.content.evidence.origin == ORIGIN_SPEC || f.kind != "component" {
                continue;
            }
            if matches!(f.predicate.as_str(), "declares_type" | "declares_program") {
                let ctx = str_of(f, "context");
                declared_ctx.insert(ctx);
                names.insert(format!("{ctx}:{}", str_of(f, "name")));
            }
        }
        // 集約・値オブジェクトと同じ名前は MODEL-CODE-NAME が見るので、ここでは見ない（同じずれを 2 度出さない）
        let mut model_names: BTreeSet<&str> = BTreeSet::new();
        for m in &input.spec.models {
            model_names.extend(m.value.aggregates.iter().map(|a| a.name.as_str()));
            model_names.extend(m.value.value_objects.iter().map(|v| v.name.as_str()));
        }
        let text = String::from_utf8_lossy(&g.bytes);
        for t in &g.value.terms {
            if t.code_name.is_empty() || model_names.contains(t.code_name.as_str()) {
                continue;
            }
            let ctxs: Vec<&str> = if t.meanings.is_empty() {
                declared_ctx.iter().copied().collect()
            } else {
                t.meanings.iter().map(|m| m.context.as_str()).collect()
            };
            let observed: Vec<&str> = ctxs.iter().copied().filter(|c| declared_ctx.contains(c)).collect();
            if observed.is_empty() {
                res.unobserved.push(Unobserved {
                    what: format!("言葉 {} の code_name {} とコードの名前の照らし合わせ（GLOSSARY-CODE-NAME）", t.term, t.code_name),
                    reason: "その言葉を使うコンテキストのコードに、型の宣言が無い（検査範囲に無い、または書く前）".into(),
                });
                continue;
            }
            if observed.iter().any(|c| names.contains(&format!("{c}:{}", t.code_name))) {
                continue;
            }
            let line = text
                .lines()
                .position(|l| {
                    let l = l.trim_start().trim_start_matches("- ");
                    l.strip_prefix("code_name:").is_some_and(|v| v.trim().trim_matches(|c| c == '"' || c == '\'') == t.code_name)
                })
                .map(|i| i + 1);
            let pos = match line {
                Some(n) => format!("{}:{n}", g.path),
                None => g.path.clone(),
            };
            res.findings.push(Finding {
                law: "GLOSSARY-CODE-NAME".into(),
                gap: report::GAP_INNER.into(),
                severity: report::SEVERITY_ERROR.into(),
                degree: 1.0,
                strength: report::STRENGTH_VERIFIED.into(),
                message: format!("言葉 {} の code_name {} に当たる型（またはプログラム）が、{} のコードにありません", t.term, t.code_name, observed.join("・")),
                question: format!("{} はコードで別の名前になっていますか。用語集とコードのどちらの名前に一致させますか", t.code_name),
                trace: vec![pos],
                ..Default::default()
            });
        }
        res
    }
}

// ---- AC-TEST ----

pub(super) struct AcTest;

impl Law for AcTest {
    fn id(&self) -> &str {
        "AC-TEST"
    }

    /// 受入基準ごとに、その ID を持つテストがあるかを見る。
    /// 重さは機能仕様の状態で変える：本番で動いている（status: live）ならエラー、機能仕様の承認が有効（実装前・実装中）なら警告、
    /// それ以外（書く途中）は見ない。承認済みかどうかは、審査・承認の記録から決める。
    /// 例外（手順書だけのテスト）は認めない（03）。
    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        if !input.tests_read {
            if !input.spec.features.is_empty() {
                res.unobserved.push(Unobserved {
                    what: "受入基準とテストの結び付き（AC-TEST）".into(),
                    reason: "テストを読むコード解析が検査範囲に無い（読めるのは Go・Java・TypeScript・Python・Rust のテスト）"
                        .into(),
                });
            }
            return res;
        }
        let mut tested: BTreeMap<&str, Vec<&Fact>> = BTreeMap::new();
        for f in input.facts {
            if f.kind == "trace" && f.predicate == "tested_by" {
                tested.entry(f.subject.as_str()).or_default().push(f);
            }
        }
        // 機能仕様は、機能全部をまとめて承認する。承認が有効なら、どの機能仕様も承認済み
        let mut approved: BTreeSet<&str> = BTreeSet::new();
        if input.signoffs.iter().any(|st| st.status == signoff::VALID && st.bundle == "feature") {
            approved.extend(input.spec.features.iter().map(|f| f.value.id.as_str()));
        }
        let mut known: BTreeSet<&str> = BTreeSet::new();
        let mut missing = 0usize;
        for ft in &input.spec.features {
            for a in &ft.value.acceptance {
                // テストの ID は、コード解析が番号だけ（AC-0001-01）にして出すので、番号どうしで比べる
                known.insert(crate::spec::id_core(&a.id));
                if tested.get(crate::spec::id_core(&a.id)).is_some_and(|v| !v.is_empty()) {
                    continue;
                }
                let (sev, state) = if ft.value.status == "live" {
                    (report::SEVERITY_ERROR, "本番で動いている")
                } else if approved.contains(ft.value.id.as_str()) {
                    (report::SEVERITY_WARNING, "承認済み")
                } else {
                    continue;
                };
                missing += 1;
                let p = match input.spec.id_pos.get(&a.id) {
                    Some(pos) => pos.to_string(),
                    None => ft.path.clone(),
                };
                res.findings.push(Finding {
                    law: "AC-TEST".into(),
                    gap: report::GAP_INNER.into(),
                    severity: sev.into(),
                    degree: 1.0,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: format!("受入基準 {} を確認するテストがありません（{} は{}）", a.id, ft.value.id, state),
                    question: format!("{} を自動のテストで確認できますか。確認できないなら、確認できる形に受入基準を書き直せますか", a.id),
                    trace: vec![p],
                    ..Default::default()
                });
            }
        }
        // テストから ID を 1 つも読めていないときは、原因（テストが検査範囲の外にある、ID を書いていない）を示す。
        if missing > 0 && tested.is_empty() {
            res.findings.push(Finding {
                law: "AC-TEST".into(),
                gap: report::GAP_INNER.into(),
                severity: report::SEVERITY_WARNING.into(),
                degree: missing as f64,
                strength: report::STRENGTH_VERIFIED.into(),
                message: "テストから受入基準の ID を 1 つも読めていません。テストのファイルが検査範囲（code.include）の外にあるか、除かれている（code.exclude）か、テストに ID を書いていません".into(),
                question: "テストのファイルを検査範囲に入れますか。テストに受入基準の ID を書きますか".into(),
                trace: vec!["spec/field.yaml".into()],
                ..Default::default()
            });
        }
        // BTreeMap なので、ID の順に並ぶ
        for (id, fs) in &tested {
            if known.contains(id) {
                continue;
            }
            let f = fs[0];
            res.findings.push(Finding {
                law: "AC-TEST".into(),
                gap: report::GAP_INNER.into(),
                severity: report::SEVERITY_WARNING.into(),
                degree: 1.0,
                strength: strength_of(&[f]),
                message: format!(
                    "テスト {} が、仕様に無い受入基準 {} を指しています",
                    str_of(f, "test"),
                    id
                ),
                question: format!(
                    "{id} は消えたか、番号が変わりましたか。テストの ID を直しますか"
                ),
                facts: vec![f.id.clone()],
                trace: vec![f.content.evidence.source.clone()],
                ..Default::default()
            });
        }
        res
    }
}

/// Go の strings.ToUpper に近い大文字化（1 文字が 1 文字に対応するものだけを変える。ß などはそのまま）。
fn go_upper(s: &str) -> String {
    s.chars()
        .map(|c| {
            let mut u = c.to_uppercase();
            match (u.next(), u.next()) {
                (Some(x), None) => x,
                _ => c,
            }
        })
        .collect()
}

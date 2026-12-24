//! 観測 → 判定 → 報告 の順に検査を行う（sdh check の中身）。

mod base;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub use base::{TempDir, compare, snapshot};

use crate::fact::{self, Fact};
use crate::gojson::Value;
use crate::law;
use crate::report::{self, Result as Report, Unobserved};
use crate::signoff;
use crate::spec::{self, FieldCode, NoSpec, Problem, Reader, Spec};
use crate::telescope::{Scope, Unread};
use crate::util::{match_glob, sha256_hex};
use crate::visual;

/// どの結果にも付ける「主張しないこと」（03）。
pub const NON_CLAIMS: &[&str] = &[
    "振る舞いが正しいこと",
    "テストの内容が受入基準と合っていること",
    "目視に漏れが無いこと",
    "AI の領域が人の領域と意味の上で食い違っていないこと",
];

/// 検査範囲の laws に関係なく必ず走らせる法則。仕様の形が崩れていると、ほかの判定の前提が成り立たず、審査・承認の失効は検査範囲で外せないため。
/// 外部のシステムの法則（EXTERNAL-*）も必ず走らせる。context-map.yaml に external を書いたこと自体が検査の求めであり、
/// 検査範囲の laws に足し忘れると、相手の変更の検査が黙って止まるため（external が無ければ何も出さない）。
const ALWAYS_ON: &[&str] = &[
    "SPEC-SCHEMA",
    "SPEC-ID",
    "SPEC-RATIONALE",
    "SIGNOFF-STALE",
    "EXTERNAL-SNAPSHOT",
    "EXTERNAL-ACL-FIELDS",
    "EXTERNAL-PUBLISHED",
    "EXTERNAL-REFRESH",
];

/// 観測事実を集める（判定はしない）。
pub fn observe(root: &Path, tool_version: &str) -> Result<(Vec<Fact>, Vec<Problem>), NoSpec> {
    let (s, mut problems) = spec::load(root)?;
    problems.extend(spec::validate(&s, tool_version));
    let mut facts = fact::from_spec(&s, &format!("sdh-spec@{tool_version}"));
    facts.extend(observe_code(&s, tool_version).facts);
    fact::sort(&mut facts);
    Ok((facts, problems))
}

/// 検査を行う。
pub fn run(root: &Path, tool_version: &str) -> Result<Report, NoSpec> {
    run_on(root, tool_version, None)
}

/// 今日の日付（YYYY-MM-DD。sdh check --today）を入力として渡して検査を行う。
/// 受容の見直しの期限を過ぎたかは、この日付と比べて決める。時計は読まない（同じ入力なら同じ結果を保つため）。
/// None なら、期限を過ぎたかを確かめず、未観測として出す。
pub fn run_on(root: &Path, tool_version: &str, today: Option<&str>) -> Result<Report, NoSpec> {
    run_with(root, tool_version, None, today)
}

/// 基点（git の ref）と今の両方で検査し、比較を付ける。new_only なら、新たに生じた指摘だけを結果に残す。
pub fn run_base(root: &Path, r#ref: &str, tool_version: &str, new_only: bool) -> Result<Report, String> {
    run_base_on(root, r#ref, tool_version, new_only, None)
}

/// run_base に、今日の日付（run_on と同じ）を渡す。基点と今の両方を、同じ日付で検査する。
pub fn run_base_on(root: &Path, r#ref: &str, tool_version: &str, new_only: bool, today: Option<&str>) -> Result<Report, String> {
    let dir = snapshot(root, r#ref)?;
    let mut base: Option<Report> = None;
    let mut base_spec: Option<Spec> = None;
    if let Ok((bs, _)) = spec::load(dir.path()) {
        base = run_with(dir.path(), tool_version, None, today).ok();
        base_spec = Some(bs);
    }
    let mut cur = run_with(root, tool_version, base_spec.as_ref(), today).map_err(|e| e.to_string())?;
    let base = base.unwrap_or_default();
    let mut c = compare(&base, &cur);
    c.base = r#ref.to_string();
    if new_only {
        cur.findings = c.new.clone();
    }
    cur.comparison = Some(c);
    if new_only {
        cur.recompute();
    }
    Ok(cur)
}

/// 基点の仕様（無ければ None）を渡して検査を行う。基点の仕様は、稼働中の仕様の変更（SPEC-LIVE-CHANGE）を見るのに使う。
/// today は、受容の見直しの期限と比べる今日の日付（run_on）。
pub fn run_with(root: &Path, tool_version: &str, base_spec: Option<&Spec>, today: Option<&str>) -> Result<Report, NoSpec> {
    let (s, mut problems) = spec::load(root)?;
    problems.extend(spec::validate(&s, tool_version));
    let mut facts = fact::from_spec(&s, &format!("sdh-spec@{tool_version}"));

    let mut r = Report { non_claims: NON_CLAIMS.iter().map(|x| x.to_string()).collect(), ..Default::default() };
    let code = observe_code(&s, tool_version);
    facts.extend(code.facts.iter().cloned());
    fact::sort(&mut facts);
    r.unobserved.extend(code.unobserved.iter().cloned());

    let selected = select_laws(&s);
    let states: Vec<signoff::State> = signoff::all_bundles(&s).iter().map(|b| signoff::evaluate(&s, b, tool_version)).collect();
    let input = law::Input {
        spec: &s,
        base: base_spec,
        facts: &facts,
        problems: &problems,
        tests_read: code.tests_read,
        visual: &code.visual,
        signoffs: &states,
    };
    let mut implemented = BTreeSet::new();
    for l in law::implemented() {
        let id = l.id().to_string();
        if selected.contains(&id) || ALWAYS_ON.contains(&id.as_str()) {
            let res = l.check(&input);
            r.findings.extend(res.findings);
            r.unobserved.extend(res.unobserved);
            r.assumptions.extend(res.assumptions);
        }
        implemented.insert(id);
    }

    let pres = law::project_laws(&input, &|id: &str| selected.contains(&format!("project/{id}")));
    r.findings.extend(pres.findings);
    r.unobserved.extend(pres.unobserved);
    if selected.contains("POLESTAR-CLEAN") {
        implemented.insert("POLESTAR-CLEAN".to_string());
        let extra = law::polestar_clean(&s, &r.findings);
        r.findings.extend(extra);
    }

    let missing: Vec<&str> = law::BUILTIN.iter().copied().filter(|id| selected.contains(*id) && !implemented.contains(*id)).collect();
    if !missing.is_empty() {
        r.unobserved.push(Unobserved {
            what: format!("法則 {}", missing.join("・")),
            reason: format!("このバージョンの sdh（{tool_version}）では未実装"),
        });
    }

    field_info(&s, &mut r, &states);
    mark_accepted(&s, &mut r, today);
    crate::decision::link(&s, &facts, &mut r.findings);
    for u in &s.unchecked {
        r.unobserved.push(Unobserved { what: u.clone(), reason: "format が無いので、形を検査していない（形は 02 の quality.yaml・operations.yaml）".into() });
    }
    r.finalize();
    Ok(r)
}

/// 検査範囲の laws（builtin/* ・project/* ・法則の ID）から、走らせる法則を決める。
fn select_laws(s: &Spec) -> BTreeSet<String> {
    let Some(f) = &s.field else { return BTreeSet::new() };
    f.value.laws.iter().flat_map(|pat| laws_matching(s, pat)).collect()
}

/// 検査範囲の laws の 1 つに当たる法則（組み込みは法則の ID、案件の法則は project/<ID>）。* は、builtin/・project/ の後ろでも使える。
/// 1 つも当たらない書き方（綴りの違いなど）は、SPEC-ID のエラーにする（黙って動かない法則を作らないため）。
pub(crate) fn laws_matching(s: &Spec, pat: &str) -> Vec<String> {
    if let Some(p) = pat.strip_prefix("project/") {
        return s.laws.iter().flat_map(|l| &l.value.laws).filter(|l| match_glob(p, &l.id)).map(|l| format!("project/{}", l.id)).collect();
    }
    let p = pat.strip_prefix("builtin/").unwrap_or(pat);
    law::BUILTIN.iter().filter(|id| match_glob(p, id)).map(|x| x.to_string()).collect()
}

fn field_info(s: &Spec, r: &mut Report, states: &[signoff::State]) {
    let Some(f) = &s.field else { return };
    r.field.digest = format!("sha256:{}", sha256_hex(&f.bytes));
    r.field.contexts = f.value.contexts.clone();
    r.field.contexts.sort();
    for st in states {
        match st.bundle.as_str() {
            "field" => r.field.examined = st.status == signoff::VALID,
            // 検査範囲は、戦術設計の承認で確かめ直される（04）
            "model" => r.field.approved = st.status == signoff::VALID,
            _ => {}
        }
    }
    for o in &f.value.out_of_field {
        r.non_claims.push(format!("検査対象外：{}（{}）", o.item, o.reason));
    }
}

type Observer = fn(&Scope, &Reader, &str) -> (Vec<Fact>, Vec<Unread>);

/// 言語ごとのコード解析。
fn observer(lang: &str) -> Option<Observer> {
    use crate::telescope::{cedar, golang, java, netcobol, python, rust, typescript};
    Some(match lang {
        "go" => |sc: &Scope, _: &Reader, v: &str| golang::observe(sc, v),
        "java" => java::observe,
        "typescript" => typescript::observe,
        "python" => python::observe,
        "netcobol" => netcobol::observe,
        "rust" => rust::observe,
        "cedar" => cedar::observe,
        _ => return None,
    })
}

#[derive(Default)]
struct CodeResult {
    facts: Vec<Fact>,
    unobserved: Vec<Unobserved>,
    tests_read: bool,
    visual: Vec<visual::Entry>,
}

/// 検査範囲の読み方（readers）に従ってコードを解析し、AI の目視を読み込む。読めない言語・読み方は、未観測として出す。
fn observe_code(s: &Spec, tool_version: &str) -> CodeResult {
    let mut out = CodeResult { visual: visual::load(&s.root), ..Default::default() };
    let code = s.field.as_ref().and_then(|f| f.value.code.as_ref());
    let sc = Scope::new(&s.root, code);
    for e in &out.visual {
        if e.status == visual::STATUS_OK {
            out.facts.push(enrich(&sc, e));
        }
    }
    let Some(code) = code else { return out };
    if code.include.is_empty() {
        return out;
    }
    if code.readers.is_empty() && !sc.files.is_empty() {
        out.unobserved.push(Unobserved {
            what: format!("コード（{}）", code.include.join("・")),
            reason: "読み方（field.yaml の code.readers）が決まっていない".into(),
        });
        return out;
    }
    for rd in &code.readers {
        if rd.by != "telescope" {
            continue;
        }
        match observer(&rd.lang) {
            Some(obs) => {
                let (fs, unread) = obs(&sc, rd, tool_version);
                out.facts.extend(fs);
                // NetCOBOL のテストは Go で書く（03）
                if rd.lang != "netcobol" {
                    out.tests_read = true;
                }
                out.unobserved.extend(unread.into_iter().map(|u| Unobserved { what: u.what, reason: u.reason }));
            }
            None => out.unobserved.push(Unobserved {
                what: format!("{} のコード", rd.lang),
                reason: format!("{} のコード解析は、このバージョンの sdh（{tool_version}）では未実装", rd.lang),
            }),
        }
    }
    for it in visual::plan(&sc, &visual_langs(code), &out.visual) {
        if it.reason == "no_visual" {
            out.unobserved.push(Unobserved {
                what: it.file.clone(),
                reason: "目視が無い（読み方が目視の言語）。sdh visual plan で、目視をする部分が分かる".into(),
            });
        }
    }
    out
}

fn visual_langs(code: &FieldCode) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for rd in &code.readers {
        if rd.by == "visual" {
            for x in &rd.extensions {
                out.entry(rd.lang.clone()).or_default().push(x.to_lowercase());
            }
        }
    }
    out
}

/// 目視の観測事実に、sdh コマンドが決める項目（出典の場所が属するコンテキストと層）を足す。
/// コンテキストと層は field.yaml の対応から決まるので、AI に書かせない。
fn enrich(sc: &Scope, e: &visual::Entry) -> Fact {
    let f = &e.fact;
    let Value::Obj(kv) = &f.content.value else { return f.clone() };
    let mut v: BTreeMap<String, Value> = kv.iter().cloned().collect();
    if let Some(p) = sc.place_of(&e.source) {
        if f.kind == "relation" {
            v.insert("from_context".into(), Value::str(&p.context));
            v.insert("from_layer".into(), Value::str(&p.layer));
        } else {
            v.insert("context".into(), Value::str(&p.context));
            v.insert("layer".into(), Value::str(&p.layer));
        }
    }
    if f.kind == "relation"
        && let Some(Value::Str(t)) = v.get("target").cloned()
        && let Some(p) = sc.place_of(&t)
    {
        v.insert("to_context".into(), Value::str(&p.context));
        v.insert("to_layer".into(), Value::str(&p.layer));
    }
    Fact::new(&f.kind, &f.axis, &f.subject, &f.predicate, Value::map(v), f.content.evidence.clone())
}

/// 目視が要る部分を返す（sdh visual plan）。
pub fn visual_plan(root: &Path) -> Result<Vec<visual::PlanItem>, NoSpec> {
    let (s, _) = spec::load(root)?;
    let code = s.field.as_ref().and_then(|f| f.value.code.as_ref());
    let sc = Scope::new(root, code);
    let langs = code.map(visual_langs).unwrap_or_default();
    Ok(visual::plan(&sc, &langs, &visual::load(root)))
}

/// 受け容れた警告に印を付ける。エラーは受け容れられない。
/// 見直しの期限（until）のある受容は、今日の日付（today）と比べ、過ぎていれば受容済みにせず警告に戻す。
/// 今日の日付が渡されていなければ、受容済みのまま出し、期限を確かめていないことを未観測として出す。
fn mark_accepted(s: &Spec, r: &mut Report, today: Option<&str>) {
    let acc = match signoff::load_acceptances(&s.root) {
        Ok(a) => a,
        Err(e) => {
            r.unobserved.push(Unobserved { what: signoff::ACCEPTANCES_PATH.into(), reason: e.to_string() });
            return;
        }
    };
    // 鍵 → 見直しの期限（空は期限なし）。同じ警告の受容が重なっていたら、期限の遅いほう（期限なしが最も遅い）を使う
    let mut untils: BTreeMap<String, &str> = BTreeMap::new();
    for a in &acc.acceptances {
        untils
            .entry(signoff::key(&a.law, &a.trace, &a.message))
            .and_modify(|u| {
                if !u.is_empty() && (a.until.is_empty() || a.until.as_str() > *u) {
                    *u = &a.until;
                }
            })
            .or_insert(&a.until);
    }
    let mut unchecked = 0;
    for f in r.findings.iter_mut() {
        if f.severity != report::SEVERITY_WARNING || f.trace.is_empty() {
            continue;
        }
        let Some(until) = untils.get(&signoff::key(&f.law, &f.trace[0], &f.message)) else { continue };
        f.accepted_until = until.to_string();
        match today {
            Some(t) if signoff::expired(until, t) => f.acceptance_expired = true,
            _ => {
                f.accepted = true;
                if today.is_none() && !until.is_empty() {
                    unchecked += 1;
                }
            }
        }
    }
    if unchecked > 0 {
        r.unobserved.push(Unobserved {
            what: format!("受容の見直しの期限（{unchecked} 件）"),
            reason: "今日の日付（--today）が渡されていないので、期限を過ぎたかを確認していない".into(),
        });
    }
}

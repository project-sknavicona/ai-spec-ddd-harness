//! 仕様どうしを比べる法則：SPEC-LIVE-CHANGE・SPEC-BLUR・DETAIL-REF・DETAIL-STALE・CONTRACT-VERSION・THRESHOLD-CHANGE。

use std::collections::{BTreeMap, BTreeSet};

use super::{Input, Law, Result};
use crate::report::{self, Finding, Unobserved};
use crate::signoff;
use crate::spec::{Event, Spec};
use crate::util::{glob, join};
use crate::yaml::{self, FromNode, Kind, Node, TypeError};

// ---- SPEC-LIVE-CHANGE ----

pub(super) struct SpecLiveChange;

struct Element {
    live: bool,
    canon: String,
    pos: String,
    /// 変更要求の affects で、この要素を指せる書き方
    names: Vec<String>,
    /// この要素を含む要素の鍵（空なら無し）。含む要素ごと消えたときは、そちらだけを出す
    parent: String,
}

/// 中身を比べるための文字列。Go は json.Marshal で比べる。ここでは構造の等しさが同じになる Debug の表記を使う。
fn canon<T: std::fmt::Debug>(v: &T) -> String {
    format!("{v:?}")
}

/// 仕様の要素を、稼働中かどうかと、中身を比べるための文字列にする。
fn elements(s: &Spec) -> BTreeMap<String, Element> {
    let mut out = BTreeMap::new();
    let pos = |id: &str, fallback: &str| -> String {
        match s.id_pos.get(id) {
            Some(p) => p.to_string(),
            None => fallback.to_string(),
        }
    };
    let mut live_ctx: BTreeMap<&str, bool> = BTreeMap::new();
    if let Some(cm) = &s.context_map {
        for c in &cm.value.contexts {
            live_ctx.insert(&c.name, c.status == "live");
            let p = match s.name_pos.get(&format!("context:{}", c.name)) {
                Some(np) => np.to_string(),
                None => cm.path.clone(),
            };
            out.insert(
                format!("context:{}", c.name),
                Element {
                    live: c.status == "live",
                    canon: canon(c),
                    pos: p,
                    names: vec![c.name.clone()],
                    parent: String::new(),
                },
            );
        }
        let is_live = |name: &str| live_ctx.get(name).copied().unwrap_or(false);
        for r in &cm.value.relations {
            let live = r.status == "live"
                || (r.status.is_empty() && is_live(&r.upstream) && is_live(&r.downstream));
            let mut body = r.clone();
            body.translations = vec![];
            out.insert(
                r.id.clone(),
                Element {
                    live,
                    canon: canon(&body),
                    pos: pos(&r.id, &cm.path),
                    names: vec![r.id.clone()],
                    parent: String::new(),
                },
            );
            for t in &r.translations {
                out.insert(
                    t.id.clone(),
                    Element {
                        live,
                        canon: canon(t),
                        pos: pos(&t.id, &cm.path),
                        names: vec![t.id.clone(), r.id.clone()],
                        parent: String::new(),
                    },
                );
            }
        }
    }
    for m in &s.models {
        let ctx = &m.value.context;
        let live = live_ctx.get(ctx.as_str()).copied().unwrap_or(false);
        for vo in &m.value.value_objects {
            out.insert(
                format!("value_object:{ctx}.{}", vo.name),
                Element {
                    live,
                    canon: canon(vo),
                    pos: m.path.clone(),
                    names: vec![vo.name.clone(), format!("{ctx}.{}", vo.name)],
                    parent: String::new(),
                },
            );
        }
        for a in &m.value.aggregates {
            let mut body = a.clone();
            body.invariants = vec![];
            body.commands = vec![];
            let key = format!("aggregate:{ctx}.{}", a.name);
            for c in &a.commands {
                out.insert(
                    format!("command:{ctx}.{}.{}", a.name, c.name),
                    Element {
                        live,
                        canon: canon(c),
                        pos: m.path.clone(),
                        names: vec![c.name.clone(), a.name.clone(), format!("{ctx}.{}", a.name)],
                        parent: key.clone(),
                    },
                );
            }
            out.insert(
                key.clone(),
                Element {
                    live,
                    canon: canon(&body),
                    pos: m.path.clone(),
                    names: vec![a.name.clone(), format!("{ctx}.{}", a.name)],
                    parent: String::new(),
                },
            );
            for inv in &a.invariants {
                out.insert(
                    inv.id.clone(),
                    Element {
                        live,
                        canon: canon(inv),
                        pos: pos(&inv.id, &m.path),
                        names: vec![inv.id.clone(), a.name.clone(), format!("{ctx}.{}", a.name)],
                        parent: key.clone(),
                    },
                );
            }
        }
        for e in &m.value.events {
            out.insert(
                format!("event:{ctx}.{}", e.name),
                Element {
                    live,
                    canon: canon(e),
                    pos: m.path.clone(),
                    names: vec![e.name.clone(), format!("{ctx}.{}", e.name)],
                    parent: String::new(),
                },
            );
        }
        for p in &m.value.policies {
            out.insert(
                p.id.clone(),
                Element {
                    live,
                    canon: canon(p),
                    pos: pos(&p.id, &m.path),
                    names: vec![p.id.clone(), p.name.clone()],
                    parent: String::new(),
                },
            );
        }
    }
    // 流れと機能仕様は、本体と、中の通しの約束・要求・受入基準に分けて比べる（affects に、変えたところの ID を書けるように）
    let child = |out: &mut BTreeMap<String, Element>, id: &str, live: bool, canon: String, path: &str, parent: &str, more: &[&str]| {
        let names = [id, parent].iter().chain(more).map(|x| x.to_string()).collect();
        out.insert(id.to_string(), Element { live, canon, pos: pos(id, path), names, parent: parent.to_string() });
    };
    for f in &s.flows {
        let live = f.value.status == "live";
        let mut body = f.value.clone();
        for x in std::mem::take(&mut body.end_to_end) {
            child(&mut out, &x.id, live, canon(&x), &f.path, &f.value.id, &[]);
        }
        out.insert(
            f.value.id.clone(),
            Element {
                live,
                canon: canon(&body),
                pos: pos(&f.value.id, &f.path),
                names: vec![f.value.id.clone()],
                parent: String::new(),
            },
        );
    }
    for f in &s.features {
        let live = f.value.status == "live";
        let mut body = f.value.clone();
        for x in std::mem::take(&mut body.requirements) {
            child(&mut out, &x.id, live, canon(&x), &f.path, &f.value.id, &[]);
        }
        for x in std::mem::take(&mut body.acceptance) {
            child(&mut out, &x.id, live, canon(&x), &f.path, &f.value.id, &[&x.requirement]);
        }
        out.insert(
            f.value.id.clone(),
            Element {
                live,
                canon: canon(&body),
                pos: pos(&f.value.id, &f.path),
                names: vec![f.value.id.clone()],
                parent: String::new(),
            },
        );
    }
    out
}

/// 要素の鍵（「種類:名前」か ID）から、表示の名前を取る。
fn label(k: &str) -> &str {
    k.find(':').map_or(k, |i| &k[i + 1..])
}

fn live_finding(k: &str, what: &str, at: String) -> Finding {
    Finding {
        law: "SPEC-LIVE-CHANGE".into(),
        gap: report::GAP_SPEC.into(),
        severity: report::SEVERITY_ERROR.into(),
        degree: 1.0,
        strength: report::STRENGTH_VERIFIED.into(),
        message: format!("稼働中の {} が、変更要求なしに{what}", label(k)),
        question: "この変更は、どの観測記録か課題から来ていますか。変更要求（spec/changes/CHG-*.yaml）の affects に書きますか".into(),
        trace: vec![at],
        ..Default::default()
    }
}

impl Law for SpecLiveChange {
    fn id(&self) -> &str {
        "SPEC-LIVE-CHANGE"
    }

    /// 基点で稼働中（live）だった要素が、変更要求なしに変わっていないかを見る。
    /// 変更要求（spec/changes/CHG-*.yaml）の affects に、その要素（ID か名前）が書かれていれば、変えてよい。
    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let Some(base) = input.base else {
            res.unobserved.push(Unobserved {
                what: "稼働中の仕様の変更（SPEC-LIVE-CHANGE）".into(),
                reason: "比較する基点が無い（sdh check --base <基点> で確認する）".into(),
            });
            return res;
        };
        let mut allowed: BTreeSet<&str> = BTreeSet::new();
        for c in &input.spec.changes {
            for a in &c.value.affects {
                allowed.insert(a);
            }
        }
        let (before, after) = (elements(base), elements(input.spec));
        // BTreeMap なので、キーの順に並ぶ
        for (k, b) in &before {
            if !b.live {
                continue;
            }
            let a = after.get(k);
            if let Some(a) = a
                && a.canon == b.canon
            {
                continue;
            }
            if a.is_none() && !b.parent.is_empty() && !after.contains_key(&b.parent) {
                continue;
            }
            if b.names.iter().any(|n| allowed.contains(n.as_str())) {
                continue;
            }
            let (what, where_) = match a {
                None => ("消えています", b.pos.clone()),
                Some(a) => ("変わっています", a.pos.clone()),
            };
            res.findings.push(live_finding(k, what, where_));
        }
        // 稼働中の要素の中に足したもの（要求・受入基準・通しの約束・操作）。中身を分けて比べるので、本体の違いには出ない
        for (k, a) in after.iter().filter(|(k, a)| !a.parent.is_empty() && !before.contains_key(*k) && !k.starts_with("INV-")) {
            if before.get(&a.parent).is_some_and(|p| p.live) && !a.names.iter().any(|n| allowed.contains(n.as_str())) {
                res.findings.push(live_finding(&a.parent, &format!("変わっています（{} を追加）", label(k)), a.pos.clone()));
            }
        }
        res
    }
}

// ---- THRESHOLD-CHANGE ----

pub(super) struct ThresholdChange;

impl Law for ThresholdChange {
    fn id(&self) -> &str {
        "THRESHOLD-CHANGE"
    }

    /// 観測記録の測った値が目標（品質の目標・運用の項目）のしきい値を外れたのに、その観測記録を出典にした変更要求が無いものを見る。警告。
    /// 読むのは人が書いた観測記録だけで、監視の仕組みには接続しない。
    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let s = input.spec;
        let targets = s.targets();
        for (file, t) in &targets {
            if t.status != "deprecated" && !t.id.is_empty() && t.measured_by.trim().is_empty() {
                res.unobserved.push(Unobserved {
                    what: format!("{}（{file}）", t.id),
                    reason: "測る手段（measured_by）が無い".into(),
                });
            }
        }
        let sourced: BTreeSet<&str> = s.changes.iter().flat_map(|c| c.value.sources.iter().map(String::as_str)).collect();
        let pos = |id: &str, fallback: &str| match s.id_pos.get(id) {
            Some(p) => p.to_string(),
            None => fallback.to_string(),
        };
        for o in &s.observations {
            let ob = &o.value;
            for m in &ob.measurements {
                // 無い目標は SPEC-ID が指摘する
                let Some((file, t)) = targets.iter().find(|(_, t)| t.id == m.target) else { continue };
                if t.status == "deprecated" {
                    continue;
                }
                let Some(th) = t.threshold.as_ref().filter(|th| th.min.is_some() || th.max.is_some()) else {
                    res.unobserved.push(Unobserved {
                        what: format!("{} の測った値（{}）", ob.id, t.id),
                        reason: "目標にしきい値（threshold）が無いので、外れたかを判定できない".into(),
                    });
                    continue;
                };
                let excess = th.excess(m.value);
                if excess <= 0.0 || sourced.contains(ob.id.as_str()) {
                    continue;
                }
                res.findings.push(Finding {
                    law: "THRESHOLD-CHANGE".into(),
                    gap: report::GAP_SPEC.into(),
                    severity: report::SEVERITY_WARNING.into(),
                    degree: excess,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: format!(
                        "観測記録 {} の測った値 {}が、{} のしきい値（{}）を外れていますが、この観測記録を出典にした変更要求がありません",
                        ob.id,
                        crate::spec::with_unit(m.value, &t.unit),
                        t.id,
                        th.text(&t.unit)
                    ),
                    question: format!(
                        "この外れに、仕様を変えて対応しますか。対応するなら、変更要求を起こしますか（sdh new change --source {} --affects <要素>）。しきい値のほうが現実に合っていないなら、目標を見直しますか",
                        ob.id
                    ),
                    trace: vec![pos(&ob.id, &o.path), pos(&t.id, file)],
                    ..Default::default()
                });
            }
        }
        res
    }
}

// ---- SPEC-BLUR ----

pub(super) struct SpecBlur;

const ORDER_WORDS: &[&str] = &[
    "前に",
    "後に",
    "してから",
    "より先",
    "の後",
    "before",
    "after",
];

/// 検証できない語：読む人や場面で解釈が変わり、満たしたかどうかを確かめられない言葉。
/// 表記の違い（「速やかに」と「すみやかに」など）は、別の語として並べる。
const VAGUE_WORDS: &[&str] = &[
    "適切に",
    "適切な",
    "速やかに",
    "すみやかに",
    "必要に応じて",
    "合理的な範囲",
    "原則として",
    "使いやすい",
    "法令を遵守",
    "法令遵守",
];

/// 文に含まれる検証できない語を、一覧の順に「」で囲んで並べる。無ければ空。
fn vague_words(text: &str) -> String {
    VAGUE_WORDS
        .iter()
        .filter(|w| text.contains(**w))
        .map(|w| format!("「{w}」"))
        .collect()
}

/// 検証できない語の警告を作る。id は要求か受入基準の ID、field は欄の名前（ears・then）。
fn vague_finding(s: &Spec, path: &str, id: &str, field: &str, text: &str) -> Option<Finding> {
    let words = vague_words(text);
    if words.is_empty() {
        return None;
    }
    let pos = match s.id_pos.get(id) {
        Some(pos) => pos.to_string(),
        None => path.to_string(),
    };
    Some(Finding {
        law: "SPEC-BLUR".into(),
        gap: report::GAP_SPEC.into(),
        severity: report::SEVERITY_WARNING.into(),
        degree: 1.0,
        strength: report::STRENGTH_VERIFIED.into(),
        message: format!("{id}：{field} に、検証できない語があります（{words}）"),
        question: format!(
            "{words}は、何がどうなれば満たしたと言えますか。数・条件・例で書けますか"
        ),
        trace: vec![pos],
        ..Default::default()
    })
}

impl Law for SpecBlur {
    fn id(&self) -> &str {
        "SPEC-BLUR"
    }

    /// 要求が曖昧（どこに触れるかが決まっておらず、何通りもの実装が考えられる）でないかを見る（02 の「曖昧な仕様」）。警告。
    /// 要求の ears と受入基準の then に、検証できない語が無いかも見る。
    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let s = input.spec;
        let mut policy_order: BTreeSet<&str> = BTreeSet::new();
        for m in &s.models {
            for p in &m.value.policies {
                if let Some(o) = &p.order
                    && (!o.before.is_empty() || !o.after.is_empty())
                {
                    policy_order.insert(&p.id);
                    policy_order.insert(&p.name);
                }
            }
        }
        for f in &s.features {
            for r in &f.value.requirements {
                res.findings
                    .extend(vague_finding(s, &f.path, &r.id, "ears", &r.ears));
                let p = match s.id_pos.get(&r.id) {
                    Some(pos) => pos.to_string(),
                    None => f.path.clone(),
                };
                let mut add = |msg: String, q: String| {
                    res.findings.push(Finding {
                        law: "SPEC-BLUR".into(),
                        gap: report::GAP_SPEC.into(),
                        severity: report::SEVERITY_WARNING.into(),
                        degree: 1.0,
                        strength: report::STRENGTH_VERIFIED.into(),
                        message: format!("{}：{}", r.id, msg),
                        question: q,
                        trace: vec![p.clone()],
                        ..Default::default()
                    });
                };
                let t = match &r.touches {
                    Some(t) if !t.elements.is_empty() || !t.flows.is_empty() => t,
                    _ => {
                        add(
                            "どの集約・方針・流れに触れるかが書かれていません（touches が無いか、コンテキストだけ）".into(),
                            "この要求は、どのコンテキストの、どの集約か方針に触れますか。どの順で処理しますか".into(),
                        );
                        continue;
                    }
                };
                for el in &t.elements {
                    if s.name_pos.contains_key(&format!("value_object:{el}")) && t.flows.is_empty()
                    {
                        add(
                            format!(
                                "値オブジェクト {el} に触れるのに、その値をやり取りする流れが書かれていません"
                            ),
                            format!("{el} は、どの流れで、どのコンテキストへ運ばれますか"),
                        );
                    }
                }
                let has_order_word = ORDER_WORDS.iter().any(|w| r.ears.contains(w));
                if has_order_word
                    && !t
                        .elements
                        .iter()
                        .any(|el| policy_order.contains(el.as_str()))
                {
                    add(
                        "処理の順序に関わる言葉があるのに、順序（order）を持つ方針を参照していません".into(),
                        "その順序は、どの方針で決まっていますか。方針に order として書きますか".into(),
                    );
                }
            }
            for a in &f.value.acceptance {
                res.findings
                    .extend(vague_finding(s, &f.path, &a.id, "then", &a.then));
            }
        }
        res
    }
}

// ---- DETAIL-REF・DETAIL-STALE ----

#[derive(Debug, Default)]
struct DetailFront {
    format: String,
    derives_from: Vec<DerivesFrom>,
}

#[derive(Debug, Default)]
struct DerivesFrom {
    id: String,
    blob: String,
}

/// Go の型の名前（エラーの文面用）。
const GO_DERIVES_FROM: &str = r#"struct { ID string "yaml:\"id\""; Blob string "yaml:\"blob\"" }"#;

/// Go の yaml.v3 の「cannot unmarshal」のエラー。
fn type_error(n: &Node, into: &str) -> TypeError {
    let shown = if n.kind == Kind::Scalar {
        format!(" `{}`", n.value)
    } else {
        String::new()
    };
    TypeError {
        line: n.line,
        message: format!(
            "line {}: cannot unmarshal {}{} into {}",
            n.line,
            tag_name(n),
            shown,
            into
        ),
    }
}

impl FromNode for DerivesFrom {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        if n.kind != Kind::Map {
            if !n.is_null() {
                errs.push(type_error(n, GO_DERIVES_FROM));
            }
            return Self::default();
        }
        DerivesFrom {
            id: yaml::field(n, "id", errs),
            blob: yaml::field(n, "blob", errs),
        }
    }
}

impl FromNode for DetailFront {
    fn from_node(n: &Node, errs: &mut Vec<TypeError>) -> Self {
        if n.kind != Kind::Map {
            if !n.is_null() {
                errs.push(type_error(n, "law.detailFront"));
            }
            return Self::default();
        }
        // Go と同じく、文書に書かれた項目の順にエラーを並べる
        let mut out = DetailFront::default();
        for (k, v) in n.pairs() {
            match k.value.as_str() {
                "format" => out.format = FromNode::from_node(v, errs),
                "derives_from" if v.kind != Kind::Seq && !v.is_null() => {
                    errs.push(type_error(v, &format!("[]{GO_DERIVES_FROM}")));
                    out.derives_from = vec![];
                }
                "derives_from" => out.derives_from = FromNode::from_node(v, errs),
                _ => {}
            }
        }
        out
    }
}

/// Go の yaml.v3 の型の名前（エラーの文面用）。
fn tag_name(n: &Node) -> &'static str {
    match n.kind {
        Kind::Seq => "!!seq",
        Kind::Map => "!!map",
        Kind::Alias => "!!alias",
        Kind::Scalar if n.is_null() => "!!null",
        Kind::Scalar if !n.plain => "!!str",
        Kind::Scalar if yaml::resolve_int(&n.value).is_some() => "!!int",
        Kind::Scalar if yaml::resolve_float(&n.value).is_some() => "!!float",
        Kind::Scalar if yaml::resolve_bool(&n.value).is_some() => "!!bool",
        Kind::Scalar => "!!str",
    }
}

/// Go の yaml.Unmarshal に近いエラーの書き方で読む。
fn unmarshal_front(src: &str) -> std::result::Result<DetailFront, String> {
    let n = match yaml::parse(src) {
        Ok(Some(n)) => n,
        Ok(None) => return Ok(DetailFront::default()),
        Err(e) => return Err(format!("yaml: {e}")),
    };
    let mut errs = vec![];
    let v = DetailFront::from_node(&n, &mut errs);
    if !errs.is_empty() {
        let msgs: Vec<String> = errs.into_iter().map(|e| e.message).collect();
        return Err(format!("yaml: unmarshal errors:\n  {}", msgs.join("\n  ")));
    }
    Ok(v)
}

/// AI の領域の置き場所。
pub const DETAIL_DIR: &str = "spec/detail";

type DetailFiles = (
    Vec<String>,
    BTreeMap<String, DetailFront>,
    BTreeMap<String, String>,
);

/// AI の領域のファイルを読んで、先頭の YAML（--- で囲んだ部分）を返す。
fn detail_files(root: &std::path::Path) -> DetailFiles {
    let ms = glob(root, &format!("{DETAIL_DIR}/*.md"));
    let mut files = vec![];
    let mut fronts = BTreeMap::new();
    let mut errs = BTreeMap::new();
    for rel in ms {
        files.push(rel.clone());
        let Ok(b) = std::fs::read(join(root, &rel)) else {
            errs.insert(rel, "読めない".to_string());
            continue;
        };
        let b = replace_crlf(&b);
        if !b.starts_with(b"---\n") {
            errs.insert(rel, "先頭に --- で囲んだ YAML（derives_from）が無い".into());
            continue;
        }
        let Some(end) = find(&b[4..], b"\n---") else {
            errs.insert(rel, "先頭の YAML が --- で閉じていない".into());
            continue;
        };
        let fm = match unmarshal_front(&String::from_utf8_lossy(&b[4..4 + end])) {
            Ok(fm) => fm,
            Err(e) => {
                errs.insert(rel, format!("先頭の YAML を読めない：{e}"));
                continue;
            }
        };
        if fm.format != "sdh/detail@1" {
            errs.insert(rel, "format は sdh/detail@1 でなければならない".into());
            continue;
        }
        if fm.derives_from.is_empty() {
            errs.insert(
                rel,
                "derives_from が無い（どの決定から導いたかが分からない詳細は置かない）".into(),
            );
            continue;
        }
        fronts.insert(rel, fm);
    }
    (files, fronts, errs)
}

fn replace_crlf(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\r' && i + 1 < b.len() && b[i + 1] == b'\n' {
            out.push(b'\n');
            i += 2;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

pub(super) struct DetailLaw {
    pub id: &'static str,
}

impl Law for DetailLaw {
    fn id(&self) -> &str {
        self.id
    }

    /// AI の領域（spec/detail/）の詳細が、人の領域の実在する要素を指しているか（DETAIL-REF）、
    /// その要素のファイルが詳細を書いた後に変わっていないか（DETAIL-STALE）を見る（01 の P7、02）。
    /// 意味の上で食い違っていないかは見ない（AI レビュアーとテストが見る）。
    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let (files, fronts, errs) = detail_files(&input.spec.root);
        for f in &files {
            if let Some(e) = errs.get(f) {
                if self.id == "DETAIL-REF" {
                    res.findings.push(Finding {
                        law: "DETAIL-REF".into(),
                        gap: report::GAP_SPEC.into(),
                        severity: report::SEVERITY_ERROR.into(),
                        degree: 1.0,
                        strength: report::STRENGTH_VERIFIED.into(),
                        message: format!("AI の領域の詳細の形が違います：{e}"),
                        question: "この詳細は、どの決定（人の領域の要素）から導いたものですか"
                            .into(),
                        trace: vec![f.clone()],
                        ..Default::default()
                    });
                }
                continue;
            }
            let Some(front) = fronts.get(f) else { continue };
            for d in &front.derives_from {
                let file = pos_file_of(input.spec, &d.id);
                if file.is_empty() {
                    if self.id == "DETAIL-REF" {
                        res.findings.push(Finding {
                            law: "DETAIL-REF".into(),
                            gap: report::GAP_SPEC.into(),
                            severity: report::SEVERITY_ERROR.into(),
                            degree: 1.0,
                            strength: report::STRENGTH_VERIFIED.into(),
                            message: format!("AI の領域の詳細が、人の領域に無い要素 {} を指しています", d.id),
                            question: format!("{} は消えたか、名前が変わりましたか。詳細の derives_from を直しますか", d.id),
                            trace: vec![f.clone()],
                            ..Default::default()
                        });
                    }
                    continue;
                }
                if self.id != "DETAIL-STALE" {
                    continue;
                }
                let Ok(b) = std::fs::read(join(&input.spec.root, &file)) else {
                    continue;
                };
                if signoff::file_blob_id(&input.spec.root, &b) == d.blob || signoff::blob_id(&b) == d.blob {
                    continue;
                }
                res.findings.push(Finding {
                    law: "DETAIL-STALE".into(),
                    gap: report::GAP_SPEC.into(),
                    severity: report::SEVERITY_WARNING.into(),
                    degree: 1.0,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: format!("AI の領域の詳細が古くなっています（{} のある {} が、詳細を書いた後に変わった）", d.id, file),
                    question: "詳細を、今の決定に合わせて書き直しますか".into(),
                    trace: vec![f.clone(), file.clone()],
                    ..Default::default()
                });
            }
        }
        res
    }
}

fn pos_file_of(s: &Spec, el: &str) -> String {
    if let Some(p) = s.id_pos.get(el) {
        return p.file.clone();
    }
    for k in ["aggregate", "value_object", "event", "command", "context"] {
        if let Some(p) = s.name_pos.get(&format!("{k}:{el}")) {
            return p.file.clone();
        }
    }
    String::new()
}

// ---- CONTRACT-VERSION ----

pub(super) struct ContractVersion;

impl Law for ContractVersion {
    fn id(&self) -> &str {
        "CONTRACT-VERSION"
    }

    /// 基点と比べて、公開するイベントの中身（fields）が変わったのに版（version）が上がっていないかを見る。
    /// コードの中のイベントの形との照合は行わない（仕様の中の宣言どうしを比べる）。
    fn check(&self, input: &Input) -> Result {
        let mut res = Result::default();
        let Some(base) = input.base else {
            res.unobserved.push(Unobserved {
                what: "公開の契約の版（CONTRACT-VERSION）".into(),
                reason: "比較する基点が無い（sdh check --base <基点> で確認する）".into(),
            });
            return res;
        };
        let collect = |s: &Spec| -> BTreeMap<String, (Event, String)> {
            let mut out = BTreeMap::new();
            for m in &s.models {
                for e in &m.value.events {
                    let p = match s.name_pos.get(&format!("event:{}@{}", e.name, m.path)) {
                        Some(np) => np.to_string(),
                        None => m.path.clone(),
                    };
                    out.insert(format!("{}.{}", m.value.context, e.name), (e.clone(), p));
                }
            }
            out
        };
        let (before, after) = (collect(base), collect(input.spec));
        let zero = (Event::default(), String::new());
        for (k, (b, _)) in &before {
            let (a, a_pos) = after.get(k).unwrap_or(&zero);
            if !b.published || a.name.is_empty() || !a.published {
                continue; // 消えた・公開をやめたイベントは、稼働中なら SPEC-LIVE-CHANGE が見る
            }
            let changed = fields_of(b) != fields_of(a);
            if a.version < b.version {
                res.findings.push(Finding {
                    law: "CONTRACT-VERSION".into(),
                    gap: report::GAP_SPEC.into(),
                    severity: report::SEVERITY_ERROR.into(),
                    degree: 1.0,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: format!("公開するイベント {k} の版が {} から {} に下がっています", b.version, a.version),
                    question: "版を下げた理由は何ですか。受け取る側は、同じ版で中身が違うものを受け取ることになりませんか".into(),
                    trace: vec![a_pos.clone()],
                    ..Default::default()
                });
            } else if changed && a.version == b.version {
                res.findings.push(Finding {
                    law: "CONTRACT-VERSION".into(),
                    gap: report::GAP_SPEC.into(),
                    severity: report::SEVERITY_ERROR.into(),
                    degree: 1.0,
                    strength: report::STRENGTH_VERIFIED.into(),
                    message: format!(
                        "公開するイベント {k} の中身（fields）が変わったのに、版が {} のままです",
                        a.version
                    ),
                    question:
                        "版を上げますか。受け取る側が古い版のまま受け取れるよう、古い版も残しますか"
                            .into(),
                    trace: vec![a_pos.clone()],
                    ..Default::default()
                });
            }
        }
        res
    }
}

fn fields_of(e: &Event) -> Vec<String> {
    let mut out: Vec<String> = e
        .fields
        .iter()
        .map(|f| format!("{}:{}", f.name, f.r#type))
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vague_words_found_in_list_order() {
        assert_eq!(
            vague_words("注文を受けたとき、システムは速やかに、適切な通知を送らなければならない"),
            "「適切な」「速やかに」"
        );
        assert_eq!(vague_words("個人情報は、法令を遵守して扱う"), "「法令を遵守」");
        assert_eq!(vague_words("画面は使いやすい"), "「使いやすい」");
    }

    #[test]
    fn vague_words_absent() {
        assert_eq!(
            vague_words("注文を受けたとき、システムは 5 秒以内に受付番号を返さなければならない"),
            ""
        );
        // 一覧の語そのものでなければ拾わない（「適切」だけ、「原則」だけ）。
        assert_eq!(vague_words("適切性の検査の結果が 0 件である"), "");
        assert_eq!(vague_words("原則 P4 に従う"), "");
    }
}

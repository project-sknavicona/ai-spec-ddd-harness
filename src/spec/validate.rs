//! 語彙・ID・参照を確かめる。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;

use super::types::*;
use super::{Pos, Problem, Spec};
use crate::util::{base, dir, ext, join, q};

// 閉じた語彙。広げるときは形式の版を上げる。
pub const STATUSES: &[&str] = &["live", "deprecated"];
pub const ROLES: &[&str] = &["stellar-core", "orbital"];
pub const RELATION_PATTERN: &[&str] = &[
    "customer-supplier",
    "conformist",
    "anticorruption-layer",
    "open-host-service",
    "published-language",
    "shared-kernel",
    "partnership",
    "separate-ways",
];
pub const TR_SOURCES: &[&str] = &["raw", "upstream"];
pub const READER_BY: &[&str] = &["telescope", "visual"];
pub const TELESCOPE_LANGS: &[&str] = &["go", "java", "typescript", "python", "netcobol", "rust", "cedar"];
pub const ENCODINGS: &[&str] = &["utf-8", "shift_jis", "euc-jp"];
pub const COBOL_FORMATS: &[&str] = &["fixed", "free"];
pub const CHANGE_KINDS: &[&str] = &["add", "modify", "shrink", "remove"];
/// 変更要求の原因の種類：環境の変化・学習・初期の要求定義の不備の訂正。
pub const CAUSE_ENVIRONMENT: &str = "environment";
pub const CAUSE_LEARNING: &str = "learning";
pub const CAUSE_CORRECTION: &str = "correction";
/// 一人で通してよい工程として書ける名前（review.solo.stages）。field・strategy は、もとから審査。
pub const SOLO_STAGES: &[&str] = &["model", "feature", "verify", "change"];
pub const CHANGE_CAUSES: &[&str] = &[CAUSE_ENVIRONMENT, CAUSE_LEARNING, CAUSE_CORRECTION];
/// 根拠（basis）の種類：法令・契約・規格・内部の規則。
pub const BASIS_KINDS: &[&str] = &["law", "contract", "standard", "internal-rule", "decision"];
pub const FACT_KINDS: &[&str] = &[
    "component",
    "relation",
    "capability",
    "state",
    "effect",
    "authority",
    "contract",
    "convention",
    "translation",
    "runtime",
    "trace",
];
pub const LAW_SELECTOR_KEYS: &[&str] = &["context", "role", "layer"];
/// 目的語側（object）だけで使える選び方。行き先の名前（例：os/exec）。
pub const LAW_OBJECT_ONLY_KEYS: &[&str] = &["target"];

// ID は <種類>-<番号>、下位の ID は <種類>-<親の番号>-<番号>。どちらも後ろに、何のための要素かを表すキーワードを付けてよい（FEAT-0009-DOOD）
static RE_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^([A-Z][A-Z0-9]*)-([0-9]{{4,}})(?:-({}))?$", super::ID_KEYWORD)).unwrap());
static RE_SUB_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^([A-Z][A-Z0-9]*)-([0-9]{{4,}})-([0-9]{{2,}})(?:-({}))?$", super::ID_KEYWORD)).unwrap());
static RE_DIGEST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^sha256:[0-9a-f]{64}$").unwrap());

/// 外部のシステムの約束の写しを置く場所。
pub const EXTERNAL_DIR: &str = "spec/external/";

/// 外部の写しのパスが、spec/external/ の下を指しているか（.. や絶対パスを含まない）。
pub fn external_snapshot_path_ok(p: &str) -> bool {
    p.starts_with(EXTERNAL_DIR) && p.len() > EXTERNAL_DIR.len() && !p.contains('\\') && p.split('/').all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

/// 語彙・ID・参照を確かめる。tool_version は sdh コマンドの版。
pub fn validate(s: &Spec, tool_version: &str) -> Vec<Problem> {
    let mut v = Validator { s, out: vec![] };
    v.harness(tool_version);
    v.duplicates();
    let ctx = v.context_map();
    v.field(&ctx);
    v.contract_contexts(&ctx);
    v.glossary(&ctx);
    let vos = v.models(&ctx);
    v.relations(&ctx, &vos);
    let flow_ids = v.flows(&ctx, &vos);
    v.features(&ctx, &flow_ids);
    v.laws(&ctx);
    v.polestars();
    v.changes();
    v.targets();
    v.observations();
    v.stories();
    v.decisions();
    v.out.sort_by(|a, b| a.file.cmp(&b.file).then(a.line.cmp(&b.line)));
    v.out
}

struct Validator<'a> {
    s: &'a Spec,
    out: Vec<Problem>,
}

fn contains(xs: &[impl AsRef<str>], x: &str) -> bool {
    xs.iter().any(|s| s.as_ref() == x)
}

impl Validator<'_> {
    fn add(&mut self, law: &str, p: &Pos, message: String) {
        self.out.push(Problem { law: law.into(), file: p.file.clone(), line: p.line, message });
    }

    fn id_pos(&self, id: &str, fallback: &str) -> Pos {
        self.s.id_pos.get(id).cloned().unwrap_or(Pos { file: fallback.into(), line: 0 })
    }

    fn name_pos(&self, kind: &str, name: &str, fallback: &str) -> Pos {
        // 同じ名前がほかのファイルにもあるので、そのファイルの中の位置を先に見る
        let key = format!("{kind}:{name}");
        self.s.name_pos.get(&format!("{key}@{fallback}")).or_else(|| self.s.name_pos.get(&key)).cloned().unwrap_or(Pos { file: fallback.into(), line: 0 })
    }

    fn enumv(&mut self, p: &Pos, what: &str, val: &str, allowed: &[&str]) {
        if val.is_empty() || contains(allowed, val) {
            return;
        }
        if what == "status" && (val == "draft" || val == "approved") {
            self.add(
                "SPEC-SCHEMA",
                p,
                format!(
                    "status {} は書きません。書く途中か承認済みかは、審査・承認の記録から sdh コマンドが決めます（status に書くのは live・deprecated だけ。書く途中なら status を書かない）",
                    q(val)
                ),
            );
            return;
        }
        self.add("SPEC-SCHEMA", p, format!("{what} {} は使えません（使えるのは {}）", q(val), allowed.join("・")));
    }

    /// ID の形と種類（接頭辞）を確かめる。parent が空でなければ、下位の ID（REQ-0012-01 など）として親の番号と揃っているかも見る。
    fn expect_id(&mut self, id: &str, prefix: &str, parent: &str, p: &Pos) {
        if id.is_empty() {
            return;
        }
        if parent.is_empty() {
            let Some(m) = RE_ID.captures(id) else {
                self.add("SPEC-ID", p, format!("ID {} の形が違います（{prefix}-<4 桁以上の番号>。後ろに -<英大文字のキーワード> を付けてよい）", q(id)));
                return;
            };
            if &m[1] != prefix {
                self.add("SPEC-ID", p, format!("ID {} の種類が違います（ここでは {prefix}-）", q(id)));
            }
            return;
        }
        let Some(m) = RE_SUB_ID.captures(id) else {
            self.add("SPEC-ID", p, format!("ID {} の形が違います（{prefix}-<機能仕様の番号>-<2 桁以上の番号>。後ろに -<英大文字のキーワード> を付けてよい）", q(id)));
            return;
        };
        if &m[1] != prefix {
            self.add("SPEC-ID", p, format!("ID {} の種類が違います（ここでは {prefix}-）", q(id)));
        }
        if let Some(pm) = RE_ID.captures(parent)
            && pm[2] != m[2]
        {
            self.add("SPEC-ID", p, format!("ID {} の番号が、機能仕様 {parent} の番号と揃っていません", q(id)));
        }
    }

    /// 一人で通す条件（review.solo）の値を確かめる。
    fn solo(&mut self) {
        let Some(h) = &self.s.harness else { return };
        let Some(sp) = h.value.review.as_ref().and_then(|r| r.solo.as_ref()) else { return };
        let p = Pos { file: h.path.clone(), line: 0 };
        for st in &sp.stages {
            if !SOLO_STAGES.contains(&st.as_str()) {
                self.add("SPEC-SCHEMA", &p, format!("review.solo.stages の {} は使えません（使えるのは {}）", q(st), SOLO_STAGES.join("・")));
            }
        }
        for t in &sp.trusted {
            if t.trim().is_empty() {
                self.add("SPEC-SCHEMA", &p, "review.solo.trusted に、空の値があります（git の user.email を書く）".into());
            }
        }
        for (name, v) in [("max_contexts", sp.max_contexts), ("max_corrections", sp.max_corrections), ("max_rounds", sp.max_rounds)] {
            if v.is_some_and(|n| n < 0) {
                self.add("SPEC-SCHEMA", &p, format!("review.solo.{name} は 0 以上の数です"));
            }
        }
    }

    /// 見直しを提案する目安（review.rework）の値を確かめる。
    fn rework(&mut self) {
        let Some(h) = &self.s.harness else { return };
        let Some(rw) = h.value.review.as_ref().and_then(|r| r.rework.as_ref()) else { return };
        let p = Pos { file: h.path.clone(), line: 0 };
        for (name, v) in [("rounds", rw.rounds), ("max_stages", rw.max_stages)] {
            if v.is_some_and(|n| n < 0) {
                self.add("SPEC-SCHEMA", &p, format!("review.rework.{name} は 0 以上の数です"));
            }
        }
        for (name, v) in [("diff_percent", rw.diff_percent), ("root_percent", rw.root_percent), ("feature_percent", rw.feature_percent)] {
            if v.is_some_and(|n| !(0..=100).contains(&n)) {
                self.add("SPEC-SCHEMA", &p, format!("review.rework.{name} は 0 から 100 までの数（百分率）です"));
            }
        }
    }

    fn harness(&mut self, tool_version: &str) {
        self.solo();
        self.rework();
        let Some(h) = &self.s.harness else { return };
        if h.value.min_tool_version.is_empty() {
            return;
        }
        let p = Pos { file: h.path.clone(), line: 0 };
        let Some(need) = parse_version(&h.value.min_tool_version) else {
            self.add("SPEC-SCHEMA", &p, format!("min_tool_version {} の形が違います（例：0.1.0）", q(&h.value.min_tool_version)));
            return;
        };
        if let Some(have) = parse_version(tool_version)
            && have < need
        {
            self.add("SPEC-SCHEMA", &p, format!("sdh コマンドの版 {tool_version} は、min_tool_version {} より古いので使えません", h.value.min_tool_version));
        }
    }

    fn duplicates(&mut self) {
        for (id, ps) in &self.s.id_all {
            if ps.len() < 2 {
                continue;
            }
            for p in &ps[1..] {
                self.add("SPEC-ID", p, format!("ID {} が重複しています（最初は {}）", q(id), ps[0]));
            }
        }
        // キーワードだけを変えて、同じ番号を 2 度使っていないか（テストは番号の部分で受入基準を指すので、番号が同じだと結び付けを取り違える）
        let mut by_core: std::collections::BTreeMap<&str, Vec<&String>> = std::collections::BTreeMap::new();
        for id in self.s.id_all.keys() {
            by_core.entry(super::id_core(id)).or_default().push(id);
        }
        let dups: Vec<(String, Vec<String>)> = by_core.into_iter().filter(|(_, v)| v.len() > 1).map(|(c, v)| (c.to_string(), v.into_iter().cloned().collect())).collect();
        for (core, ids) in dups {
            if let Some(p) = self.s.id_all.get(&ids[1]).and_then(|ps| ps.first()).cloned() {
                self.add("SPEC-ID", &p, format!("番号 {core} を、キーワードを変えて 2 度使っています（{}）", ids.join("・")));
            }
        }
    }

    /// コンテキストの名前から定義への表を返す。
    fn context_map(&mut self) -> BTreeMap<String, Context> {
        let mut out = BTreeMap::new();
        let Some(cm) = &self.s.context_map else { return out };
        for c in &cm.value.contexts {
            let p = self.name_pos("context", &c.name, &cm.path);
            if out.contains_key(&c.name) {
                self.add("SPEC-ID", &p, format!("コンテキスト {} が重複しています", q(&c.name)));
                continue;
            }
            out.insert(c.name.clone(), c.clone());
            self.enumv(&p, "status", &c.status, STATUSES);
            self.enumv(&p, "role", &c.role, ROLES);
            if let Some(e) = &c.external {
                self.external(&p, &c.name, e);
            }
        }
        out
    }

    /// 外部のシステムの約束の、写しの置き場所とハッシュ値の形を見る。写しの中身とハッシュ値が合うかは、EXTERNAL-SNAPSHOT が見る。
    fn external(&mut self, p: &Pos, name: &str, e: &External) {
        if !e.snapshot.is_empty() && !external_snapshot_path_ok(&e.snapshot) {
            self.add(
                "SPEC-SCHEMA",
                p,
                format!("外部 {} の写し {} は、spec/external/ の下に置きます（.. や絶対パスは使えません）", q(name), q(&e.snapshot)),
            );
        }
        if !e.digest.is_empty() && !RE_DIGEST.is_match(&e.digest) {
            self.add("SPEC-SCHEMA", p, format!("外部 {} の digest {} は、sha256:<16 進 64 桁> の形で書きます", q(name), q(&e.digest)));
        }
        // 照合の材料の書き漏れは、検査が黙って飛ばされるので、形の誤りにする
        if e.uses.is_empty() {
            self.add("SPEC-SCHEMA", p, format!("外部 {} に、使う操作・イベント（uses）がありません。何を使うかが無いと、相手の変更の影響を照合できません", q(name)));
        }
        let is_model = self.s.published.contains_key(&e.snapshot);
        let mut seen = BTreeSet::new();
        for u in &e.uses {
            if !u.name.is_empty() && !seen.insert(u.name.as_str()) {
                self.add("SPEC-ID", p, format!("外部 {} の uses に、{} が重複しています", q(name), q(&u.name)));
            }
            if u.fields.is_empty() {
                self.add("SPEC-SCHEMA", p, format!("外部 {} の {} に、使う項目（fields）がありません", q(name), q(&u.name)));
            }
            if u.r#type.is_empty() {
                self.add("SPEC-SCHEMA", p, format!("外部 {} の {} に、翻訳する層の型の名前（type）がありません（EXTERNAL-ACL-FIELDS が照合する）", q(name), q(&u.name)));
            }
            if is_model && u.version.is_none() {
                self.add("SPEC-SCHEMA", p, format!("外部 {} の {} に、前提にするイベントの版（version）がありません。写しが ほかの案件の model.yaml のときは必須です（EXTERNAL-PUBLISHED が照合する）", q(name), q(&u.name)));
            }
        }
    }

    /// 根拠（basis）の種類が、閉じた語彙にあるかを見る。種類と参照先が書いてあるかは、形の検査が見る。
    fn basis(&mut self, p: &Pos, bs: &[Basis]) {
        for b in bs {
            self.enumv(p, "basis の kind", &b.kind, BASIS_KINDS);
        }
    }

    fn need_context(&mut self, ctx: &BTreeMap<String, Context>, name: &str, p: &Pos) {
        if name.is_empty() {
            return;
        }
        if !ctx.contains_key(name) {
            self.add("SPEC-ID", p, format!("コンテキスト {} は context-map.yaml にありません", q(name)));
        }
    }

    fn field(&mut self, ctx: &BTreeMap<String, Context>) {
        let Some(f) = &self.s.field else { return };
        let p = Pos { file: f.path.clone(), line: 0 };
        for c in &f.value.contexts {
            self.need_context(ctx, c, &p);
        }
        for pat in &f.value.laws {
            // project/* は、案件の法則がまだ無くても書いておける
            if pat != "project/*" && crate::check::laws_matching(self.s, pat).is_empty() {
                self.add("SPEC-ID", &p, format!("laws の {} に当たる法則がありません。組み込みの法則は builtin/<ID>、案件の法則（spec/laws.yaml）は project/<ID> で書きます（ID のキーワードも省かない。* も使えます）", q(pat)));
            }
        }
        let Some(code) = &f.value.code else { return };
        for r in &code.readers {
            self.enumv(&p, "readers の by", &r.by, READER_BY);
            if r.by == "telescope" {
                self.enumv(&p, "コード解析で読む言語", &r.lang, TELESCOPE_LANGS);
            }
            self.enumv(&p, "encoding", &r.encoding, ENCODINGS);
            if r.by == "visual" && r.extensions.is_empty() {
                self.add("SPEC-SCHEMA", &p, format!("目視で読む言語 {} には、ファイルの拡張子（extensions）が必要です", q(&r.lang)));
            }
            if r.lang == "netcobol" {
                self.enumv(&p, "NetCOBOL の format", &r.format, COBOL_FORMATS);
            }
        }
        for cc in &code.contexts {
            self.need_context(ctx, &cc.context, &p);
            if let Some(c) = ctx.get(&cc.context)
                && !c.layers.is_empty()
                && !contains(&c.layers, &cc.layer)
            {
                self.add("SPEC-ID", &p, format!("層 {} は、コンテキスト {} の layers にありません", q(&cc.layer), q(&cc.context)));
            }
        }
    }

    fn glossary(&mut self, ctx: &BTreeMap<String, Context>) {
        let Some(g) = &self.s.glossary else { return };
        let p = Pos { file: g.path.clone(), line: 0 };
        for t in &g.value.terms {
            for m in &t.meanings {
                self.need_context(ctx, &m.context, &p);
            }
        }
    }

    /// 値オブジェクトの名前の集まりを返す。
    fn models(&mut self, ctx: &BTreeMap<String, Context>) -> BTreeSet<String> {
        let mut vos = BTreeSet::new();
        for m in &self.s.models {
            let p = Pos { file: m.path.clone(), line: 0 };
            let d = dir(&m.path);
            let folder = base(&d);
            if !m.value.context.is_empty() && m.value.context != folder {
                self.add("SPEC-ID", &p, format!("context {} が、置き場所のフォルダー名 {} と違います", q(&m.value.context), q(folder)));
            }
            self.need_context(ctx, &m.value.context, &p);
            let mut seen = BTreeSet::new();
            for vo in &m.value.value_objects {
                if !seen.insert(vo.name.clone()) {
                    self.add("SPEC-ID", &p, format!("値オブジェクト {} が重複しています", q(&vo.name)));
                }
                vos.insert(vo.name.clone());
            }
            for a in &m.value.aggregates {
                for inv in &a.invariants {
                    let ip = self.id_pos(&inv.id, &m.path);
                    self.expect_id(&inv.id, "INV", "", &ip);
                    self.basis(&ip, &inv.basis);
                }
                for c in &a.commands {
                    // 遷移は、遷移元（from）と遷移先（to）の組で書く。片方だけでは遷移にならず、遷移の法則（STATE-*）が読めない
                    if c.from.is_empty() != c.to.is_empty() {
                        let cp = self.s.name_pos.get(&format!("command:{}@{}", c.name, m.path)).cloned().unwrap_or(p.clone());
                        let (have, lack) = if c.to.is_empty() { ("from", "to") } else { ("to", "from") };
                        self.add(
                            "SPEC-SCHEMA",
                            &cp,
                            format!("集約 {} の操作 {} に {have} だけがあります。遷移は from（遷移元）と to（遷移先）の両方を書きます（{lack} がありません）", a.name, c.name),
                        );
                    }
                }
            }
            for pol in &m.value.policies {
                let pp = self.id_pos(&pol.id, &m.path);
                self.expect_id(&pol.id, "POL", "", &pp);
                self.basis(&pp, &pol.basis);
            }
            for e in &m.value.events {
                let ep = self.name_pos("event", &e.name, &m.path);
                if e.published && e.fields.is_empty() {
                    self.add(
                        "SPEC-SCHEMA",
                        &ep,
                        format!("公開するイベント {} には、中身（fields）が必要です。公開の契約の版を確かめるため（CONTRACT-VERSION）", e.name),
                    );
                }
                if e.published && e.version < 1 {
                    self.add("SPEC-SCHEMA", &ep, format!("公開するイベント {} には、1 以上の版（version）が必要です", e.name));
                }
                let mut names = BTreeSet::new();
                for f in &e.fields {
                    if !names.insert(f.name.clone()) {
                        self.add("SPEC-ID", &ep, format!("イベント {} の項目 {} が重複しています", e.name, q(&f.name)));
                    }
                }
            }
        }
        vos
    }

    fn relations(&mut self, ctx: &BTreeMap<String, Context>, vos: &BTreeSet<String>) {
        let Some(cm) = &self.s.context_map else { return };
        for r in &cm.value.relations {
            let p = self.id_pos(&r.id, &cm.path);
            self.expect_id(&r.id, "REL", "", &p);
            self.need_context(ctx, &r.upstream, &p);
            self.need_context(ctx, &r.downstream, &p);
            self.enumv(&p, "pattern", &r.pattern, RELATION_PATTERN);
            self.enumv(&p, "status", &r.status, STATUSES);
            for c in &r.carries {
                if !self.s.models.is_empty() && !vos.contains(c) {
                    self.add("SPEC-ID", &p, format!("値オブジェクト {} は、どのモデルにもありません", q(c)));
                }
            }
            for t in &r.translations {
                let tp = self.id_pos(&t.id, &cm.path);
                self.expect_id(&t.id, "TR", "", &tp);
                self.enumv(&tp, "source", &t.source, TR_SOURCES);
                self.basis(&tp, &t.basis);
                if !t.value.is_empty() && !contains(&r.carries, &t.value) {
                    self.add("SPEC-ID", &tp, format!("変換の値 {} は、関係 {} の carries にありません", q(&t.value), r.id));
                }
            }
        }
    }

    /// 流れの ID の集まりを返す。
    fn flows(&mut self, ctx: &BTreeMap<String, Context>, vos: &BTreeSet<String>) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        let mut rels: BTreeMap<String, Relation> = BTreeMap::new();
        if let Some(cm) = &self.s.context_map {
            for r in &cm.value.relations {
                rels.insert(r.id.clone(), r.clone());
            }
        }
        for f in &self.s.flows {
            let fl = &f.value;
            let p = self.id_pos(&fl.id, &f.path);
            ids.insert(fl.id.clone());
            self.expect_id(&fl.id, "FLOW", "", &p);
            self.file_matches_id(&f.path, &fl.id, &p);
            self.enumv(&p, "status", &fl.status, STATUSES);
            if !fl.carries.is_empty() && !self.s.models.is_empty() && !vos.contains(&fl.carries) {
                self.add("SPEC-ID", &p, format!("値オブジェクト {} は、どのモデルにもありません", q(&fl.carries)));
            }
            for (i, st) in fl.steps.iter().enumerate() {
                let sp = Pos { file: f.path.clone(), line: 0 };
                self.need_context(ctx, &st.context, &sp);
                if i == 0 {
                    if !st.via.is_empty() {
                        self.add("SPEC-ID", &sp, "流れの最初のステップに via は書けません".into());
                    }
                    continue;
                }
                if st.via.is_empty() {
                    self.add("SPEC-SCHEMA", &sp, format!("流れの {} 番目のステップ（{}）に via がありません", i + 1, st.context));
                    continue;
                }
                let Some(r) = rels.get(&st.via) else {
                    self.add("SPEC-ID", &sp, format!("関係 {} は context-map.yaml にありません", q(&st.via)));
                    continue;
                };
                let prev = &fl.steps[i - 1].context;
                if &r.upstream != prev || r.downstream != st.context {
                    self.add(
                        "SPEC-ID",
                        &sp,
                        format!("関係 {} は {} → {} を結んでいません（{} → {} です）", st.via, prev, st.context, r.upstream, r.downstream),
                    );
                }
            }
            for e in &fl.end_to_end {
                let ep = self.id_pos(&e.id, &f.path);
                self.expect_id(&e.id, "E2E", "", &ep);
            }
        }
        ids
    }

    fn features(&mut self, ctx: &BTreeMap<String, Context>, flow_ids: &BTreeSet<String>) {
        for f in &self.s.features {
            let ft = &f.value;
            let p = self.id_pos(&ft.id, &f.path);
            self.expect_id(&ft.id, "FEAT", "", &p);
            self.file_matches_id(&f.path, &ft.id, &p);
            self.enumv(&p, "status", &ft.status, STATUSES);
            let mut reqs = BTreeSet::new();
            for r in &ft.requirements {
                let rp = self.id_pos(&r.id, &f.path);
                self.expect_id(&r.id, "REQ", &ft.id, &rp);
                reqs.insert(r.id.clone());
                self.basis(&rp, &r.basis);
                let Some(t) = &r.touches else { continue };
                self.need_context(ctx, &t.context, &rp);
                for fl in &t.flows {
                    if !flow_ids.contains(fl) {
                        self.add("SPEC-ID", &rp, format!("流れ {} はありません", q(fl)));
                    }
                }
                for el in &t.elements {
                    if !self.element_exists(el) {
                        self.add("SPEC-ID", &rp, format!("要素 {} は仕様にありません", q(el)));
                    }
                }
                for c in &t.contracts {
                    if !self.contract_exists(c) {
                        self.add("SPEC-ID", &rp, format!("公開契約 {} はありません（field.yaml の external_contracts か、context-map.yaml の external・public_contracts に書いた名前を書きます）", q(c)));
                    }
                }
            }
            for a in &ft.acceptance {
                let ap = self.id_pos(&a.id, &f.path);
                self.expect_id(&a.id, "AC", &ft.id, &ap);
                if !a.requirement.is_empty() && !reqs.contains(&a.requirement) {
                    self.add("SPEC-ID", &ap, format!("要求 {} は、この機能仕様にありません", q(&a.requirement)));
                }
            }
        }
    }

    /// 公開契約（使っている外部のもの・公開しているもの）が、その名前であるかを見る。
    fn contract_exists(&self, name: &str) -> bool {
        self.s.contracts().iter().any(|(n, _)| *n == name)
    }

    /// 公開契約に書いたコンテキストがあるかを見る。
    fn contract_contexts(&mut self, ctx: &BTreeMap<String, Context>) {
        let used = self.s.field.iter().flat_map(|f| f.value.external_contracts.iter().flatten().map(|c| ("externalcontract", &c.name, &c.contexts, &f.path)));
        let public = self.s.context_map.iter().flat_map(|m| m.value.public_contracts.iter().flatten().map(|c| ("publiccontract", &c.name, &c.contexts, &m.path)));
        for (kind, name, contexts, path) in used.chain(public).collect::<Vec<_>>() {
            let p = self.name_pos(kind, name, path);
            for c in contexts {
                self.need_context(ctx, c, &p);
            }
        }
        // 依存は名前で指すので、同じ名前の契約が 2 つあると、どちらに依存しているかが決まらない
        let mut seen = BTreeSet::new();
        let mut dups = BTreeSet::new();
        for (name, _) in self.s.contracts() {
            if !name.is_empty() && !seen.insert(name) {
                dups.insert(name);
            }
        }
        for name in dups {
            let kind = if self.s.name_pos.contains_key(&format!("externalcontract:{name}")) { "externalcontract" } else { "publiccontract" };
            let p = self.name_pos(kind, name, "spec/strategic/context-map.yaml");
            self.add("SPEC-ID", &p, format!("公開契約 {} が重複しています（external_contracts・external・public_contracts を通して、違う名前にします）", q(name)));
        }
    }

    /// ID か名前（集約・値オブジェクト・イベント・コマンド・コンテキスト）で要素があるかを見る。
    fn element_exists(&self, el: &str) -> bool {
        if self.s.id_pos.contains_key(el) {
            return true;
        }
        if ["aggregate", "value_object", "event", "command", "context"].iter().any(|k| self.s.name_pos.contains_key(&format!("{k}:{el}"))) {
            return true;
        }
        // 方針の名前と、コンテキストを付けた名前（同じ名前が 2 つのコンテキストにあるとき、片方だけを指す）
        self.s.models.iter().map(|m| &m.value).any(|m| {
            m.policies.iter().any(|p| p.name == el)
                || el.split_once('.').is_some_and(|(c, n)| {
                    c == m.context && (m.aggregates.iter().any(|x| x.name == n) || m.value_objects.iter().any(|x| x.name == n) || m.events.iter().any(|x| x.name == n))
                })
        })
    }

    fn laws(&mut self, ctx: &BTreeMap<String, Context>) {
        let Some(l) = &self.s.laws else { return };
        for law in &l.value.laws {
            let p = self.id_pos(&law.id, &l.path);
            self.expect_id(&law.id, "LAW", "", &p);
            let Some(fb) = &law.forbid else { continue };
            self.enumv(&p, "forbid の kind", &fb.kind, FACT_KINDS);
            for (is_object, sel) in [(false, &fb.subject), (true, &fb.object)] {
                for (k, val) in sel {
                    match k.as_str() {
                        "context" => self.need_context(ctx, val, &p),
                        "role" => self.enumv(&p, "role", val, ROLES),
                        "layer" => {}
                        "target" if is_object => {}
                        _ => {
                            let mut keys: Vec<&str> = LAW_SELECTOR_KEYS.to_vec();
                            if is_object {
                                keys.extend(LAW_OBJECT_ONLY_KEYS);
                            }
                            let side = if is_object { "object" } else { "subject" };
                            self.add("SPEC-SCHEMA", &p, format!("{side} の選び方 {} は使えません（使えるのは {}）", q(k), keys.join("・")));
                        }
                    }
                }
            }
        }
    }

    fn polestars(&mut self) {
        let Some(ps) = &self.s.polestars else { return };
        for p in &ps.value.polestars {
            if p.path.is_empty() {
                continue;
            }
            if !join(&self.s.root, &p.path).exists() {
                self.add("SPEC-ID", &Pos { file: ps.path.clone(), line: 0 }, format!("手本コードのファイル {} がありません", q(&p.path)));
            }
        }
    }

    fn changes(&mut self) {
        for c in &self.s.changes {
            let ch = &c.value;
            let p = self.id_pos(&ch.id, &c.path);
            self.expect_id(&ch.id, "CHG", "", &p);
            self.file_matches_id(&c.path, &ch.id, &p);
            self.enumv(&p, "kind", &ch.kind, CHANGE_KINDS);
            self.enumv(&p, "cause", &ch.cause, CHANGE_CAUSES);
            for src in &ch.sources {
                if src.starts_with("OBS-") && !self.s.id_pos.contains_key(src) {
                    self.add("SPEC-ID", &p, format!("観測記録 {} はありません", q(src)));
                }
            }
            for a in &ch.affects {
                if !self.element_exists(a) && !self.contract_exists(a) {
                    self.add("SPEC-ID", &p, format!("要素 {} は仕様にありません", q(a)));
                }
            }
        }
    }

    fn stories(&mut self) {
        for st in &self.s.stories {
            let p = self.id_pos(&st.value.id, &st.path);
            self.expect_id(&st.value.id, "STORY", "", &p);
            self.file_matches_id(&st.path, &st.value.id, &p);
        }
        for f in &self.s.features {
            for story in &f.value.stories {
                if !self.s.stories.iter().any(|s| &s.value.id == story) {
                    let p = self.id_pos(&f.value.id, &f.path);
                    self.add("SPEC-ID", &p, format!("ストーリー {} はありません", q(story)));
                }
            }
        }
        for c in &self.s.changes {
            let story = &c.value.story;
            if !story.is_empty() && !self.s.stories.iter().any(|s| &s.value.id == story) {
                let p = self.id_pos(&c.value.id, &c.path);
                self.add("SPEC-ID", &p, format!("ストーリー {} はありません", q(story)));
            }
        }
    }

    fn observations(&mut self) {
        for o in &self.s.observations {
            let p = self.id_pos(&o.value.id, &o.path);
            self.expect_id(&o.value.id, "OBS", "", &p);
            self.file_matches_id(&o.path, &o.value.id, &p);
            for r in &o.value.relates_to {
                if !self.element_exists(r) {
                    self.add("SPEC-ID", &p, format!("要素 {} は仕様にありません", q(r)));
                }
            }
            let known: BTreeSet<&str> = self.s.targets().iter().map(|(_, t)| t.id.as_str()).collect();
            for m in &o.value.measurements {
                if !m.target.is_empty() && !known.contains(m.target.as_str()) {
                    self.add("SPEC-ID", &p, format!("目標 {} は quality.yaml・operations.yaml にありません", q(&m.target)));
                }
            }
        }
    }

    /// 設計判断（ADR の先頭の YAML）の ID と、関わるもの（relates_to）を確かめる。
    /// relates_to に書けるのは、法則の ID（組み込み・laws.yaml）と、仕様の要素（ID・名前）と、コンテキストの名前。
    fn decisions(&mut self) {
        for d in &self.s.decisions {
            let p = self.id_pos(&d.value.id, &d.path);
            self.expect_id(&d.value.id, "ADR", "", &p);
            self.file_matches_id(&d.path, &d.value.id, &p);
            for r in &d.value.relates_to {
                if !crate::law::BUILTIN.contains(&r.as_str()) && !self.element_exists(r) {
                    self.add("SPEC-ID", &p, format!("関わるもの {} は、法則にも仕様の要素にもありません", q(r)));
                }
            }
        }
    }

    /// 目標（品質の目標 QLT-・運用の項目 OPS-）の ID・状態・しきい値・関わる要素を確かめる。
    fn targets(&mut self) {
        for (file, t) in self.s.targets() {
            let prefix = if self.s.quality.as_ref().is_some_and(|d| d.path == file) { "QLT" } else { "OPS" };
            let p = self.id_pos(&t.id, file);
            self.expect_id(&t.id, prefix, "", &p);
            self.enumv(&p, "status", &t.status, STATUSES);
            if let Some(th) = &t.threshold {
                match (th.min, th.max) {
                    (None, None) => self.add("SPEC-SCHEMA", &p, format!("{} のしきい値（threshold）に min も max もありません", t.id)),
                    (Some(a), Some(b)) if a > b => self.add("SPEC-SCHEMA", &p, format!("{} のしきい値は、min（{a}）が max（{b}）より大きくなっています", t.id)),
                    _ => {}
                }
            }
            for r in &t.relates_to {
                if !self.element_exists(r) {
                    self.add("SPEC-ID", &p, format!("要素 {} は仕様にありません", q(r)));
                }
            }
        }
    }

    /// ファイル名が ID と揃っているかを見る（FLOW-0001.yaml の中の ID は FLOW-0001）。
    fn file_matches_id(&mut self, file: &str, id: &str, p: &Pos) {
        if id.is_empty() {
            return;
        }
        let b = base(file);
        let stem = b.strip_suffix(ext(file)).unwrap_or(b);
        if stem != id {
            self.add("SPEC-ID", p, format!("ファイル名 {} と ID {} が揃っていません", q(b), q(id)));
        }
    }
}

/// "0.1.0" を数の組にする（先頭の v は除く）。
pub fn parse_version(s: &str) -> Option<[u64; 3]> {
    let parts: Vec<&str> = s.strip_prefix('v').unwrap_or(s).split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let mut out = [0u64; 3];
    for (i, p) in parts.iter().enumerate() {
        out[i] = p.parse().ok()?;
    }
    Some(out)
}

/// 根拠の種類の、人が読む呼び名。
pub fn basis_kind_label(kind: &str) -> &str {
    match kind {
        "law" => "法令",
        "contract" => "契約",
        "standard" => "規格",
        "internal-rule" => "内部の規則",
        "decision" => "設計判断",
        other => other,
    }
}

/// 根拠を 1 行にする（例：「法令：消費税法 第 29 条」）。複数あれば「、」でつなぐ。
pub fn basis_text(bs: &[Basis]) -> String {
    bs.iter().map(|b| format!("{}：{}", basis_kind_label(&b.kind), b.r#ref)).collect::<Vec<_>>().join("、")
}

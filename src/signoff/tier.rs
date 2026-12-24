//! 工程成果物に要る確かめ方を、工程成果物の中身から決める（04 の「一人で通す」）。
//! harness.yaml の review.solo の条件をすべて満たす工程成果物は、承認（書いた人以外）の代わりに、審査（書いた本人でもよい）で確かめられる。
//! 決めるのは中身（どの工程か、どのファイルを含むか、いくつのコンテキストにまたがるか、など）で、誰が書いたかでは決めない。

use std::collections::BTreeSet;

use super::{KIND_APPROVAL, KIND_EXAMINATION, files, load_review, parse, pos_file};
use crate::spec::{CAUSE_CORRECTION, Solo, Spec};
use crate::telescope::match_path;

/// またがるコンテキストの数の上限の既定値。
pub const DEFAULT_MAX_CONTEXTS: i64 = 1;
/// AI レビューの回数の上限の既定値。
pub const DEFAULT_MAX_ROUNDS: i64 = 4;

/// 工程成果物に要る確かめ方。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tier {
    /// 要る確かめ方（examination / approval）
    pub kind: &'static str,
    /// 一人で通す条件（review.solo）が書かれていて、この工程が、もとは承認の工程か
    pub policy: bool,
    /// 承認が要る理由（policy が true で、kind が approval のとき）
    pub reasons: Vec<String>,
}

impl Tier {
    /// 一人で通せる（もとは承認の工程を、審査で確かめられる）か。
    pub fn solo(&self) -> bool {
        self.policy && self.kind == KIND_EXAMINATION
    }
}

/// 一人で通す条件。書かれていなければ None。
pub fn solo_policy(s: &Spec) -> Option<&Solo> {
    s.harness.as_ref()?.value.review.as_ref()?.solo.as_ref()
}

/// 信頼する作者の一覧に入っているか（大文字と小文字は区別しない）。
pub fn trusted(p: &Solo, who: &str) -> bool {
    p.trusted.iter().any(|t| t.trim().eq_ignore_ascii_case(who.trim()))
}

/// 工程成果物がまたがるコンテキスト（モデルのファイルから読む）。
fn contexts_of(fs: &[String]) -> Vec<String> {
    let mut out = BTreeSet::new();
    for f in fs {
        if let Some(c) = f.strip_prefix("spec/contexts/").and_then(|r| r.strip_suffix("/model.yaml")) {
            out.insert(c.to_string());
        }
    }
    out.into_iter().collect()
}

/// 工程成果物のファイルにある要素を直した、不備の訂正（cause: correction）の変更要求。自分自身（change:<ID>）は数えない。
pub fn corrections_on(s: &Spec, bundle: &str, fs: &[String]) -> Vec<String> {
    let me = bundle.strip_prefix("change:").unwrap_or("");
    let inside: BTreeSet<&str> = fs.iter().map(String::as_str).collect();
    let mut out = vec![];
    for c in &s.changes {
        let ch = &c.value;
        if ch.cause != CAUSE_CORRECTION || ch.id == me {
            continue;
        }
        if ch.affects.iter().any(|a| inside.contains(pos_file(s, a).as_str())) {
            out.push(ch.id.clone());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// 工程成果物に要る確かめ方を決める。
pub fn tier(s: &Spec, bundle: &str) -> Tier {
    let Ok((st, id)) = parse(bundle) else { return Tier { kind: KIND_APPROVAL, ..Default::default() } };
    if st.kind == KIND_EXAMINATION {
        return Tier { kind: KIND_EXAMINATION, ..Default::default() };
    }
    let Some(p) = solo_policy(s) else { return Tier { kind: KIND_APPROVAL, ..Default::default() } };
    let mut reasons = vec![];
    if !p.stages.iter().any(|x| x == st.name) {
        reasons.push(format!("工程 {} が、一人で通してよい工程（review.solo.stages）に入っていない", st.name));
    }
    let fs = files(s, bundle).unwrap_or_default();
    let hits: Vec<&str> = fs.iter().filter(|f| p.always_approve.iter().any(|g| match_path(g, f))).map(String::as_str).collect();
    if !hits.is_empty() {
        reasons.push(format!("必ず承認が要るファイル（review.solo.always_approve）を含む：{}", hits.join("・")));
    }
    let max_ctx = p.max_contexts.unwrap_or(DEFAULT_MAX_CONTEXTS);
    let ctxs = contexts_of(&fs);
    if ctxs.len() as i64 > max_ctx {
        reasons.push(format!("{} 個のコンテキストにまたがる（上限 {max_ctx}）：{}", ctxs.len(), ctxs.join("・")));
    }
    if let Some(max) = p.max_corrections {
        let cor = corrections_on(s, bundle, &fs);
        if cor.len() as i64 > max {
            reasons.push(format!("不備の訂正（cause: correction）の変更要求が {} 件ある（上限 {max}）：{}", cor.len(), cor.join("・")));
        }
    }
    if st.name == "change" && s.changes.iter().rfind(|d| d.value.id == id).is_some_and(|c| c.value.rollback.trim().is_empty()) {
        reasons.push("変更要求に、ロールバックの手順（rollback）が書かれていない".into());
    }
    let max_rounds = p.max_rounds.unwrap_or(DEFAULT_MAX_ROUNDS);
    if let Ok(Some(r)) = load_review(&s.root, bundle)
        && r.round > max_rounds
    {
        reasons.push(format!("AI レビューが {} 回目で、まだ収束していない（上限 {max_rounds} 回）", r.round));
    }
    Tier { kind: if reasons.is_empty() { KIND_EXAMINATION } else { KIND_APPROVAL }, policy: true, reasons }
}

//! CI で、審査・承認の記録を確かめる（04 の「誰が審査・承認できるか」の 3）。

use std::collections::BTreeSet;

use super::{
    FORMAT, KIND_APPROVAL, KIND_EXAMINATION, PANEL_BY, VALID, evaluate_record, kind_text, load, panel_record_problems, parse, review_problems, solo_policy, stem, tier, trusted,
};
use crate::spec::Spec;

/// CI で見つかった、審査・承認の記録の問題。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Problem {
    pub file: String,
    pub message: String,
}

/// 範囲（base..head。base が空なら全履歴）で足されたか変えられた審査・承認の記録を確かめる。
///   - 記録が、今の内容に対して有効か（失効した記録を足していないか）
///   - 記録をコミットした人が、記録の by（確かめた人）と同じか
///   - 承認の記録なら、工程成果物のファイルを最後に変えたコミットの作者が、承認した人と違うか
///   - 一人で通した記録（承認の工程の審査）なら、中身が条件を満たすか、確かめた人が信頼する作者か、AI レビューの記録が今の中身に対してあるか、
///     確かめた人が同じ範囲で条件（spec/harness.yaml）を変えていないか
///
/// 人の同一性は、git のコミットの作者のメールアドレスで比べる。作者は書き換えられるので、
/// 署名付きのコミットの必須化や、記録とワークフローのファイルの所有者レビュー（CODEOWNERS）と組み合わせる。
/// git は、git の操作（テストで差し替える）。
pub fn check_records(s: &Spec, git: &dyn Fn(&[&str]) -> Result<String, String>, base: &str, head: &str, tool_version: &str) -> Vec<Problem> {
    let mut out = vec![];
    let rng = if base.is_empty() { head.to_string() } else { format!("{base}..{head}") };
    // -c：マージコミットの中で足した・直した記録（どの親とも違うもの）も受け取る。付けないと、マージコミットのファイルは 1 つも出ない
    let changed = match git(&["log", "-c", "--format=", "--name-only", "-z", &rng, "--", "spec/approvals", "spec/examinations"]) {
        Ok(c) => c,
        Err(e) => return vec![Problem { file: String::new(), message: format!("git の履歴を読めません: {e}") }],
    };
    let mut seen = BTreeSet::new();
    let pre = crate::gitx::prefix(git);
    for f in changed.split(['\0', '\n']) {
        let Some(f) = crate::gitx::under(&pre, f.trim()) else { continue };
        if f.is_empty() || seen.contains(f) || !f.ends_with(".yaml") {
            continue;
        }
        seen.insert(f.to_string());
        let kind = if f.starts_with("spec/examinations/") { KIND_EXAMINATION } else { KIND_APPROVAL };
        let bundle = stem(f);
        let p = |m: String| Problem { file: f.to_string(), message: m };
        let rec = match load(&s.root, kind, &bundle) {
            Ok(Some(r)) => r,
            Ok(None) => continue, // 範囲の中で消された記録
            Err(e) => {
                out.push(p(e));
                continue;
            }
        };
        // 取り消し（sdh undo）で、履歴にあった前の記録に戻したもの：新しい確かめではないので検査しない
        // （その記録は、足されたときに検査を受けている。中身が変わっていれば失効として sdh status に出る）
        if restored(git, head, f) {
            continue;
        }
        if rec.kind != kind || rec.bundle != bundle || rec.format != FORMAT {
            out.push(p("記録の形（format・kind・bundle）が、保存場所と合っていません。sdh コマンド以外で書かれた疑いがあります".into()));
            continue;
        }
        let st = evaluate_record(s, &bundle, kind, tool_version);
        if st.status != VALID {
            out.push(p(format!("{bundle} の{}は有効ではありません（{}）", kind_text(kind), st.reason)));
        }
        // AI の合議で書いた記録：人の代わりに、委任（人が sdh delegate で記録し、自分でコミットしたもの）と、合議の票で確かめ直す
        if rec.by == PANEL_BY {
            if parse(&bundle).is_ok_and(|(stg, _)| stg.kind != kind) {
                out.push(p(format!("{bundle} の AI の合議の記録は、{}の記録でなければなりません", kind_text(if kind == KIND_APPROVAL { KIND_EXAMINATION } else { KIND_APPROVAL }))));
            }
            for m in panel_record_problems(s, &rec, Some(git)) {
                out.push(p(format!("{bundle} を AI の合議で確認していますが、{m}")));
            }
            continue;
        }
        let line = git(&["log", "-1", "--format=%H %ae", head, "--", f]);
        let parts: Vec<String> = line.as_deref().unwrap_or("").split_whitespace().map(String::from).collect();
        if line.is_err() || parts.len() != 2 {
            out.push(p("記録をコミットした人を、git の履歴から読めません".into()));
            continue;
        }
        let (rec_commit, committer) = (&parts[0], &parts[1]);
        if !committer.eq_ignore_ascii_case(&rec.by) {
            out.push(p(format!("記録の by（{}）と、記録をコミットした人（{committer}）が違います", rec.by)));
        }
        // 一人で通した記録（承認の工程の審査）：中身が条件を満たすか、信頼する作者か、AI レビューの記録があるか、
        // 条件そのもの（spec/harness.yaml）を同じ人が同じ範囲で変えていないか
        if kind == KIND_EXAMINATION && parse(&bundle).is_ok_and(|(stg, _)| stg.kind == KIND_APPROVAL) {
            let t = tier(s, &bundle);
            if !t.solo() {
                let why = if t.policy { t.reasons.join("／") } else { "一人で通す条件（review.solo）が書かれていない".to_string() };
                out.push(p(format!("{bundle} は、一人では通せません（書いた人以外の承認が要る）：{why}")));
            }
            if !solo_policy(s).is_some_and(|sp| trusted(sp, &rec.by)) {
                out.push(p(format!("{bundle} を一人で通した人（{}）が、信頼する作者の一覧（review.solo.trusted）に入っていません", rec.by)));
            }
            for m in review_problems(s, &bundle) {
                out.push(p(format!("{bundle} を一人で通していますが、{m}")));
            }
            if let Ok(authors) = git(&["log", "--format=%ae", &rng, "--", "spec/harness.yaml"])
                && authors.split('\n').any(|a| !a.trim().is_empty() && a.trim().eq_ignore_ascii_case(&rec.by))
            {
                out.push(p(format!(
                    "{bundle} を一人で通した人（{}）が、同じ範囲で spec/harness.yaml（一人で通す条件のあるファイル）を変えています。条件の変更は、別の人が確認してから使います",
                    rec.by
                )));
            }
        }
        if kind != KIND_APPROVAL {
            continue;
        }
        for fb in &rec.files {
            if fb.path.contains('#') {
                continue;
            }
            let Ok(author) = git(&["log", "-1", "--format=%ae", rec_commit, "--", &fb.path]) else { continue };
            let a = author.trim();
            if !a.is_empty() && a.eq_ignore_ascii_case(&rec.by) {
                out.push(p(format!("{} を最後に書いた人（{a}）が、{bundle} を承認しています。承認は書いた人以外しかできません", fb.path)));
            }
        }
    }
    out
}

/// 今の記録（head の版）が、履歴の前のほうにあった版と同じ中身か（sdh undo で前の記録に戻したか）。
/// head の版と違う版を挟んで、同じブロブがもっと前にあれば、戻したものとみなす。
fn restored(git: &dyn Fn(&[&str]) -> Result<String, String>, head: &str, f: &str) -> bool {
    let Ok(log) = git(&["log", "--format=%H", head, "--", f]) else { return false };
    let blobs: Vec<Option<String>> = log
        .split('\n')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(|c| git(&["rev-parse", "--verify", "-q", &format!("{c}:./{f}")]).ok().map(|b| b.trim().to_string()).filter(|b| !b.is_empty()))
        .collect();
    let Some(Some(cur)) = blobs.first() else { return false };
    let mut other = false;
    for b in &blobs[1..] {
        if b.as_deref() != Some(cur.as_str()) {
            other = true;
        } else if other {
            return true;
        }
    }
    false
}

//! CI で、審査・承認の記録を確かめる（04 の「誰が審査・承認できるか」の 3）。

use std::collections::BTreeSet;

use super::{FORMAT, KIND_APPROVAL, KIND_EXAMINATION, VALID, evaluate, kind_text, load, stem};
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
///   - 承認の記録なら、部分集合のファイルを最後に変えたコミットの作者が、承認した人と違うか
///
/// 人の同一性は、git のコミットの作者のメールアドレスで比べる。作者は書き換えられるので、
/// 署名付きのコミットの必須化や、記録とワークフローのファイルの所有者レビュー（CODEOWNERS）と組み合わせる。
/// git は、git の操作（テストで差し替える）。
pub fn check_records(s: &Spec, git: &dyn Fn(&[&str]) -> Result<String, String>, base: &str, head: &str, tool_version: &str) -> Vec<Problem> {
    let mut out = vec![];
    let rng = if base.is_empty() { head.to_string() } else { format!("{base}..{head}") };
    let changed = match git(&["log", "--format=", "--name-only", &rng, "--", "spec/approvals", "spec/examinations"]) {
        Ok(c) => c,
        Err(e) => return vec![Problem { file: String::new(), message: format!("git の履歴を読めません: {e}") }],
    };
    let mut seen = BTreeSet::new();
    for f in changed.split('\n') {
        let f = f.trim();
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
        if rec.kind != kind || rec.bundle != bundle || rec.format != FORMAT {
            out.push(p("記録の形（format・kind・bundle）が、置き場所と合っていません。sdh コマンド以外で書かれた疑いがあります".into()));
            continue;
        }
        let st = evaluate(s, &bundle, tool_version);
        if st.status != VALID {
            out.push(p(format!("{bundle} の{}は有効ではありません（{}）", kind_text(kind), st.reason)));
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

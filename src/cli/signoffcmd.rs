//! sdh examine・approve・accept・status・attest・recheck・ci。

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use super::flags::Flags;
use super::{EXIT_FAIL, EXIT_OK, EXIT_USAGE, Io, TODAY_USAGE, VERSION, first, report_err, root_of, today_of};
use crate::attest;
use crate::check;
use crate::forge;
use crate::impact;
use crate::gitx;
use crate::report::{self, Finding};
use crate::show;
use crate::signoff::{self, FileBlob, Record};
use crate::spec::{self, Spec};
use crate::util::{is_date, join, now_rfc3339, today_local};

fn cmd_name(kind: &str) -> &'static str {
    if kind == signoff::KIND_EXAMINATION { "examine" } else { "approve" }
}

const YES_USAGE: &str = "最後の確認（[y/N]）を y と答えたものとして進める（新しく出た要判断事項の理由は、-y でも聞く）";

const YES_UNDO_USAGE: &str = "取り消しの確認（[y/N]）を y と答えたものとして進める";

/// 確認を飛ばすフラグ（-y・--yes。Go 風に -yes・--y も同じ）。
fn is_yes_flag(a: &str) -> bool {
    matches!(a, "-y" | "--y" | "-yes" | "--yes")
}

/// 理由を 1 行読む。空なら聞き直す。入力が尽きたら None。
fn read_reason(io: &mut Io) -> Option<String> {
    loop {
        let _ = write!(io.stdout, "    理由：");
        let _ = io.stdout.flush();
        let mut line = String::new();
        match io.stdin.read_line(&mut line) {
            Ok(0) | Err(_) => return None,
            Ok(_) => {}
        }
        let t = line.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
        let _ = writeln!(io.stdout, "    理由は省略できません。そのままでよいとした理由を書いてください");
    }
}

fn read_answer(io: &mut Io) -> bool {
    let mut ans = String::new();
    let _ = io.stdin.read_line(&mut ans);
    let a = ans.trim().to_lowercase();
    a == "y" || a == "yes"
}

/// sdh examine / sdh approve。
pub fn cmd_signoff(kind: &str, args: &[String], io: &mut Io) -> i32 {
    let name = cmd_name(kind);
    let mut fs = Flags::new(name);
    fs.string("root", ".", "リポジトリの根").string("today", "", TODAY_USAGE).bool("y", YES_USAGE).bool("yes", YES_USAGE);
    // -y は、工程成果物の後ろに書いても効く（sdh examine strategy -y）。ほかのフラグは前に書く
    let (yes_args, rest): (Vec<String>, Vec<String>) = args.iter().cloned().partition(|a| is_yes_flag(a));
    if !fs.parse(&rest, io.stderr) {
        return EXIT_USAGE;
    }
    let yes = !yes_args.is_empty() || fs.flag("y") || fs.flag("yes");
    let Ok(today) = today_of(&fs, io.stderr) else { return EXIT_USAGE };
    if fs.args().len() != 1 {
        let _ = writeln!(io.stderr, "使い方: sdh {name} [-y] <工程成果物>（field・strategy・model・feature・verify・change:<ID>）");
        return EXIT_USAGE;
    }
    let bundle = fs.args()[0].clone();
    if let Err(e) = (io.check_human)() {
        let _ = writeln!(io.stderr, "{e}");
        return EXIT_USAGE;
    }
    let st = match signoff::parse(&bundle) {
        Ok((st, _)) => st,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    // 一人で通す：承認の工程の工程成果物を、書いた本人が審査で確かめる（04 の「一人で通す」）。中身が条件を満たすときだけ
    let solo = kind == signoff::KIND_EXAMINATION && st.kind == signoff::KIND_APPROVAL;
    let tier = signoff::tier(&s, &bundle);
    if (st.kind != kind && !solo) || (solo && !tier.policy) {
        let _ = writeln!(io.stderr, "工程成果物 {bundle} は{}で確認します（sdh {} {bundle}）", signoff::kind_text(st.kind), cmd_name(st.kind));
        return EXIT_USAGE;
    }
    // 同じ確かめ方の記録が今の中身に対して有効なら、確かめ直さない。何も変わっていないのに記録し直すと、
    // 確かめた回数（round）だけが増え、確かめの回数の目安や一人で通す上限の判断を狂わせるため。
    // 審査で有効な工程成果物を、書いた人以外が承認するのは、確かめ方が違うので止めない
    let cur = signoff::evaluate(&s, &bundle, VERSION);
    if cur.status == signoff::VALID && cur.kind == kind {
        let when = cur.record.as_ref().map(|r| format!("（{}・{}）", r.at.chars().take(10).collect::<String>(), r.by)).unwrap_or_default();
        let _ = writeln!(io.stderr, "工程成果物 {bundle} の{}は有効です{when}。記録の後に内容が変わっていないので、確認し直すことはありません（sdh status）", signoff::kind_text(kind));
        return EXIT_FAIL;
    }
    if solo && !tier.solo() {
        let _ = writeln!(io.stderr, "工程成果物 {bundle} は承認で確認します（sdh approve {bundle}）。一人で通す条件（spec/harness.yaml の review.solo）を満たしていません");
        for r in &tier.reasons {
            let _ = writeln!(io.stderr, "  - {r}");
        }
        return EXIT_FAIL;
    }
    // 前の工程が有効でないとき：その工程を確かめた回数が目安に達していれば、この確かめにまとめる（04 の「確かめの回数と見直し」）。
    // 達していなければ、先にその工程を確かめる
    let fold = match signoff::plan_fold(&s, &bundle, VERSION) {
        Ok(f) => f,
        Err(prev) => {
            let ps = signoff::evaluate(&s, &prev, VERSION);
            let _ = writeln!(io.stderr, "前の工程 {prev} の{}が有効ではありません。先に確認してください（sdh status）", signoff::kind_text(&ps.kind));
            return EXIT_FAIL;
        }
    };
    // まとめる前の工程に書く記録の確かめ方。審査の工程は審査、承認の工程は、この確かめと同じ（一人で通すなら、その工程も一人で通せるときだけ）
    let mut fold_kinds: Vec<(String, &'static str)> = vec![];
    for p in &fold {
        let Ok((pst, _)) = signoff::parse(p) else { continue };
        if pst.kind == signoff::KIND_EXAMINATION {
            fold_kinds.push((p.clone(), signoff::KIND_EXAMINATION));
        } else if kind == signoff::KIND_APPROVAL {
            fold_kinds.push((p.clone(), signoff::KIND_APPROVAL));
        } else if signoff::tier(&s, p).solo() {
            fold_kinds.push((p.clone(), signoff::KIND_EXAMINATION));
        } else {
            let _ = writeln!(io.stderr, "前の工程 {p} は承認が要るので、一人で通す確認にはまとめられません。書いた人以外の承認を受けてください（sdh approve {bundle}）");
            return EXIT_FAIL;
        }
    }
    let mut files = match signoff::files(&s, &bundle) {
        Ok(f) => f,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    for p in &fold {
        files.extend(signoff::files(&s, p).unwrap_or_default());
    }
    files.sort();
    files.dedup();
    let inside: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let who = gitx::user_email(&root);
    if who.is_empty() {
        let _ = writeln!(io.stderr, "確認した人が分かりません。git config user.email を設定してください");
        return EXIT_USAGE;
    }

    // 一人で通せるのは、信頼する作者の一覧に入っている人だけ。書いた人以外の目の代わりに、AI レビューの記録を求める
    if solo {
        if !signoff::solo_policy(&s).is_some_and(|p| signoff::trusted(p, &who)) {
            let _ = writeln!(
                io.stderr,
                "{who} は、信頼する作者の一覧（spec/harness.yaml の review.solo.trusted）に入っていません。書いた人以外の承認を受けてください（sdh approve {bundle}）"
            );
            return EXIT_FAIL;
        }
        let ps = signoff::review_problems(&s, &bundle);
        if !ps.is_empty() {
            let _ = writeln!(io.stdout, "{bundle} を一人で通すには、AI レビューの記録が要ります");
            for p in &ps {
                let _ = writeln!(io.stdout, "  - {p}");
            }
            return EXIT_FAIL;
        }
    }

    // 承認は、書いた人以外しかできない。手元で分かる範囲で止める（最後の検査は CI）。
    if kind == signoff::KIND_APPROVAL {
        for f in &files {
            if gitx::dirty(&root, f) {
                let _ = writeln!(io.stderr, "{f} にコミットしていない変更があります。書いた人以外が、コミットした内容を承認します");
                return EXIT_FAIL;
            }
            let a = gitx::last_author(&root, f);
            if !a.is_empty() && a.to_lowercase() == who.to_lowercase() {
                let _ = writeln!(io.stderr, "{f} を最後に書いたのはあなた（{who}）です。承認は書いた人以外しかできません");
                return EXIT_FAIL;
            }
        }
    }

    if st.name == "verify" {
        let acs: Vec<String> = s.features.iter().flat_map(|f| f.value.acceptance.iter().map(|a| a.id.clone())).collect();
        let msg = receipt_problem(&root, &acs, "");
        if !msg.is_empty() {
            let _ = writeln!(io.stdout, "{msg}");
            return EXIT_FAIL;
        }
    }

    let r = match check::run_on(&root, VERSION, today.as_deref()) {
        Ok(r) => r,
        Err(e) => return report_err(io.stderr, &e),
    };

    // 変更要求の承認の前に、影響範囲に入る受入基準が、受領証ですべて通っていることを確かめる（変更の後の再検証）。
    // 影響範囲に受入基準が無ければ、受領証は求めない（検査範囲・戦略設計だけの変更など）。承認のときに、そのことを示す。
    // affects の要素から何もたどれないとき（関係もコードも無いコンテキスト、法則など。sdh impact は、その要素を「たどれない部分」に出す）も同じ。
    let mut receipt_unchecked = String::new();
    if st.name == "change" {
        match change_receipt(&root, &s, &bundle, &r) {
            Ok(m) => receipt_unchecked = m,
            Err(msg) => {
                let _ = writeln!(io.stdout, "{msg}");
                return EXIT_FAIL;
            }
        }
    }
    let mut blocking: Vec<&Finding> = vec![];
    let mut decide: Vec<&Finding> = vec![];
    for f in &r.findings {
        if !(st.name == "verify" || touches(f, &inside)) {
            continue;
        }
        if f.severity == report::SEVERITY_ERROR {
            blocking.push(f);
        } else {
            decide.push(f);
        }
    }
    if !blocking.is_empty() {
        let _ = writeln!(io.stdout, "{bundle} に関わるエラーが {} 件あります。直してから確認してください", blocking.len());
        for f in &blocking {
            let _ = writeln!(io.stdout, "  [エラー] {} {} {}", f.law, first(&f.trace), f.message);
        }
        return EXIT_FAIL;
    }

    // 01 の P7：人が決めることだけを示す。
    let _ = writeln!(io.stdout, "{bundle} の{}", signoff::kind_text(kind));
    // 要チェック項目（sdh コマンドの規則が見つけた、人が決めること）。審査・承認のときに示す
    if let Ok(v) = show::build(&s, &bundle)
        && !v.questions.is_empty()
    {
        let _ = writeln!(io.stdout, "\n■ 要チェック項目（sdh コマンドの規則が見つけた、人が決めること）");
        let _ = write!(io.stdout, "{}", show::checks_text(&v));
    }
    if !decide.is_empty() {
        let _ = writeln!(io.stdout, "\n■ 決めること");
        for f in &decide {
            if f.accepted {
                let _ = writeln!(io.stdout, "  [受容済み{}] {} {} {}", until_note(f), f.law, first(&f.trace), f.message);
                continue;
            }
            let label = if f.acceptance_expired { format!("警告・受容の期限切れ{}", until_note(f)) } else { "警告".to_string() };
            let _ = writeln!(io.stdout, "  [{label}] {} {} {}\n    問い: {}", f.law, first(&f.trace), f.message, f.question);
        }
    }
    if !r.assumptions.is_empty() {
        let _ = writeln!(io.stdout, "\n■ 仮定（sdh コマンドはこれを前提に判定しています）");
        for a in &r.assumptions {
            let _ = writeln!(io.stdout, "  - {a}");
        }
    }
    if !r.unobserved.is_empty() {
        let _ = writeln!(io.stdout, "\n■ 未観測（sdh コマンドが検査していない範囲）");
        for u in &r.unobserved {
            let _ = writeln!(io.stdout, "  - {}：{}", u.what, u.reason);
        }
    }
    if !receipt_unchecked.is_empty() {
        let _ = writeln!(io.stdout, "\n■ 受領証で検査していないこと");
        let _ = writeln!(io.stdout, "  - {receipt_unchecked}");
    }
    // 一人で通すときは、書いた人以外の目が入らない。AI レビュアーの指摘のうち直さなかったものを、判断の材料として示す
    if solo {
        let _ = writeln!(io.stdout, "\n■ 一人で通す（書いた人以外の承認の代わりに、あなたの審査で確認します）");
        if let Ok(Some(rv)) = signoff::load_review(&root, &bundle) {
            let names: Vec<&str> = rv.reviews.iter().map(|r| r.reviewer.as_str()).collect();
            let _ = writeln!(io.stdout, "  AI レビュー：{} 回目。{}", rv.round, names.join("・"));
            let mut kept = 0;
            for r in &rv.reviews {
                for f in &r.findings {
                    kept += 1;
                    let label = if f.resolution == signoff::RESOLUTION_FALSE_POSITIVE { "指摘の誤りとした" } else { "直さないとした" };
                    let at = if f.at.is_empty() { String::new() } else { format!(" {}", f.at) };
                    let _ = writeln!(io.stdout, "  [{label}] {}{at} {}\n    理由: {}", r.reviewer, f.summary, f.reason);
                }
            }
            if kept == 0 {
                let _ = writeln!(io.stdout, "  直さずに残した指摘はありません");
            }
        }
    }
    // まとめて確かめる前の工程と、見直しの提案（提案するだけで、見直すかどうかは人が決める）
    if !fold.is_empty() {
        let _ = writeln!(io.stdout, "\n■ まとめて確認する前の工程（確認した回数が目安に達しているので、この確認にまとめます）");
        for p in &fold {
            let _ = writeln!(io.stdout, "  - {p}（これまで {} 回確認した。まとめても回数は増えない）", signoff::rounds_used(&s, p));
        }
    }
    let proposal = signoff::propose(&s, &bundle, &fold);
    if !proposal.lines.is_empty() {
        let _ = writeln!(io.stdout, "\n■ 確認の回数と変更の量");
        for l in &proposal.lines {
            let _ = writeln!(io.stdout, "  {l}");
        }
        if !proposal.over.is_empty() {
            let from = signoff::origin(&s, VERSION).unwrap_or_else(|| bundle.clone());
            let _ = writeln!(
                io.stdout,
                "  → 目安を超えています。このまま確認するほかに、工程を一から見直すこともできます（sdh restart {from} --reason <理由>。直しの起点は {from}。別の工程からも始められる）。見直すと、その工程から後の回数は 0 になります"
            );
        }
    }
    let mut snap = match signoff::snapshot(&s, &bundle) {
        Ok(x) => x,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let mut fold_snaps: Vec<(String, &'static str, Vec<FileBlob>)> = vec![];
    for (p, k) in &fold_kinds {
        match signoff::snapshot(&s, p) {
            Ok(x) => fold_snaps.push((p.clone(), k, x)),
            Err(e) => {
                let _ = writeln!(io.stderr, "{e}");
                return EXIT_USAGE;
            }
        }
    }
    let mut prev_rec = signoff::load(&root, kind, &bundle).ok().flatten();
    if prev_rec.is_none() && st.kind == signoff::KIND_APPROVAL {
        // 承認の工程は、審査（一人で通す）と承認のどちらの記録もあり得る。もう一方の記録があれば、そこからの差分を示す
        let other = if kind == signoff::KIND_APPROVAL { signoff::KIND_EXAMINATION } else { signoff::KIND_APPROVAL };
        prev_rec = signoff::load(&root, other, &bundle).ok().flatten();
    }
    if prev_rec.is_none() && st.name == "model" {
        // model の承認では、検査範囲と戦略設計の審査の時点からの差分を示す（04）
        prev_rec = merge_records(&root, &["field", "strategy"]);
    }
    // まとめて確かめるときは、前の工程の中身も示す。差分は、それぞれの工程の前回の記録から
    let mut shown = snap.clone();
    if !fold.is_empty() {
        let mut base = Record::default();
        for b in fold.iter().chain(std::iter::once(&bundle)) {
            if let Some(r) = signoff::latest_record(&root, b) {
                for f in r.files {
                    if !base_has(&base, &f.path) {
                        base.files.push(f);
                    }
                }
            }
        }
        for (_, _, fs) in &fold_snaps {
            for f in fs {
                if !shown.iter().any(|x| x.path == f.path) {
                    shown.push(f.clone());
                }
            }
        }
        shown.sort_by(|a, b| a.path.cmp(&b.path));
        prev_rec = Some(base);
    }
    show_content(io.stdout, &root, &shown, prev_rec.as_ref());

    if yes {
        let _ = writeln!(io.stdout, "\n{}します（-y）", signoff::kind_text(kind));
    } else {
        let _ = write!(io.stdout, "\n{} しますか？ [y/N] ", signoff::kind_text(kind));
        let _ = io.stdout.flush();
        if !read_answer(io) {
            let _ = writeln!(io.stdout, "やめました");
            return EXIT_FAIL;
        }
    }
    let at = now_rfc3339();
    // 残っている要判断事項（直さずに、そのままでよいと決めたもの）ごとに、理由を聞いて対処を残す（spec/resolutions/）。
    // 同じ項目がまた出たとき、前にどう決めたかを要判断事項の一覧に添えるため
    let mut answers: Vec<(String, Vec<signoff::Resolution>)> = vec![];
    for b in fold.iter().chain(std::iter::once(&bundle)) {
        let Ok(v) = show::build(&s, b) else { continue };
        if v.questions.is_empty() {
            continue;
        }
        // 前にそのまま認めた項目（鍵が同じで、最後の対処が accepted）は、一度決めたものとして聞き直さない。
        // 仕様を直して審査・承認が失効しても、同じ規則が同じ場所に出る項目の判断は変わらないため。
        // 新しく出た項目と、直した（fixed）のにまた出た項目だけ聞く
        let past = match signoff::load_resolutions(&root, b) {
            Ok(r) => r,
            Err(e) => {
                let _ = writeln!(io.stderr, "{e}");
                return EXIT_USAGE;
            }
        };
        let mut ask = vec![];
        let mut kept = vec![];
        for (i, q) in v.questions.iter().enumerate() {
            let key = signoff::resolution_key(q.rule, &q.target);
            match past.of(&key).last() {
                Some(p) if p.how == signoff::HOW_ACCEPTED => kept.push((i, q, *p)),
                _ => ask.push((i, q)),
            }
        }
        if !kept.is_empty() {
            let _ = writeln!(io.stdout, "\n■ {b} の残っている要判断事項のうち {} 件は、前にそのままでよいと決めたので、聞き直しません", kept.len());
            for (i, q, p) in &kept {
                let note = if p.note.is_empty() { String::new() } else { format!("：{}", p.note) };
                let _ = writeln!(io.stdout, "  決めること {}（{}）：{}\n    前の判断（{}・{}）{note}", i + 1, q.rule, q.title, p.at.chars().take(10).collect::<String>(), p.by);
            }
        }
        if ask.is_empty() {
            continue;
        }
        // 理由は必須（-y でも聞く）。空なら聞き直し、入力が尽きたら何も記録せずにやめる
        let _ = writeln!(io.stdout, "\n■ {b} の残っている要判断事項 {} 件を、そのままでよいと決めたものとして記録します。項目ごとに理由を書いてください（省略できません）", ask.len());
        let mut rs = vec![];
        for (i, q) in ask {
            let _ = writeln!(io.stdout, "  決めること {}（{}）：{}", i + 1, q.rule, q.title);
            let Some(line) = read_reason(io) else {
                let _ = writeln!(io.stdout, "\n理由が無いので、やめました（何も記録していません）");
                return EXIT_FAIL;
            };
            rs.push(signoff::Resolution {
                key: signoff::resolution_key(q.rule, &q.target),
                rule: q.rule.into(),
                title: q.title.clone(),
                how: signoff::HOW_ACCEPTED.into(),
                note: line,
                by: who.clone(),
                at: at.clone(),
                via: name.into(),
            });
        }
        answers.push((b.clone(), rs));
    }
    let (round, epoch) = signoff::next_round(&s, &bundle);
    let mut saved = vec![];
    // 前の工程の記録を先に書く（この工程の記録は、前の工程が有効であることを前提にする）
    for (p, k, fs) in fold_snaps {
        let rec = signoff::folded_record(&s, &p, &bundle, k, &who, &at, VERSION, fs);
        match signoff::save(&root, &rec) {
            Ok(path) => saved.push(path),
            Err(e) => {
                let _ = writeln!(io.stderr, "{e}");
                return EXIT_USAGE;
            }
        }
    }
    snap.sort_by(|a, b| a.path.cmp(&b.path));
    let rec = Record {
        format: signoff::FORMAT.into(),
        kind: kind.into(),
        bundle: bundle.clone(),
        by: who,
        at,
        tool_version: VERSION.into(),
        files: snap,
        round,
        epoch,
        via: String::new(),
    };
    match signoff::save(&root, &rec) {
        Ok(path) => saved.push(path),
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    }
    for (b, rs) in answers {
        match signoff::add_resolutions(&s, &b, rs) {
            Ok(path) => saved.push(path),
            Err(e) => {
                let _ = writeln!(io.stderr, "{e}");
                return EXIT_USAGE;
            }
        }
    }
    let count = if round > 0 { format!("。{bundle} は見直しの後 {round} 回目") } else { String::new() };
    let _ = writeln!(io.stdout, "記録しました：{}（この記録をコミットしてください{count}）", saved.join("・"));
    EXIT_OK
}

/// 変更要求の承認の前に、影響範囲に入る受入基準が、受領証ですべて通っていることを確かめる（変更の後の再検証）。
/// 通っていなければ Err（人に示す文）。受領証を検査しなかったときは、その理由を Ok で返す（検査したなら空）。
/// 影響範囲に受入基準が無ければ、受領証は求めない（検査範囲・戦略設計だけの変更など）。
/// affects の要素から何もたどれないとき（関係もコードも無いコンテキスト、法則など。sdh impact は、その要素を「たどれない部分」に出す）も同じ。
fn change_receipt(root: &Path, s: &Spec, bundle: &str, r: &report::Result) -> Result<String, String> {
    let id = signoff::parse(bundle).map(|(_, id)| id).unwrap_or_default();
    let facts = check::observe(root, VERSION).map(|x| x.0).unwrap_or_default();
    match impact::compute(s, &facts, &r.unobserved, impact::Origin::Id(&id)) {
        // 影響ありの仕様が 1 つも無いのは、affects のどの要素からも、つながりをたどれなかったとき
        Err(_) => Ok("affects の要素から影響範囲をたどれないので、テストの受領証は検査していません".into()),
        Ok(imp) if imp.spec.is_empty() => Ok("affects の要素から影響範囲をたどれないので、テストの受領証は検査していません".into()),
        Ok(imp) if imp.acceptance.is_empty() => Ok("影響範囲に受入基準が無いので、テストの受領証は検査していません（影響範囲は sdh impact で見られます）".into()),
        Ok(imp) => {
            let msg = receipt_problem(root, &imp.acceptance, &format!("変更要求 {id} の影響範囲（sdh impact {id}）に入る受入基準のうち、"));
            if msg.is_empty() { Ok(String::new()) } else { Err(msg) }
        }
    }
}

fn base_has(r: &Record, path: &str) -> bool {
    r.files.iter().any(|f| f.path == path)
}

fn merge_records(root: &Path, bundles: &[&str]) -> Option<Record> {
    let mut out = Record::default();
    for b in bundles {
        if let Ok(Some(r)) = signoff::load(root, signoff::KIND_EXAMINATION, b) {
            out.files.extend(r.files);
        }
    }
    if out.files.is_empty() { None } else { Some(out) }
}

/// 前回の記録からの差分を示す。前回が無ければ、ファイルの一覧と行数を示す。
fn show_content(w: &mut dyn Write, root: &Path, snap: &[FileBlob], prev: Option<&Record>) {
    let old: BTreeMap<&str, &str> = prev.map(|p| p.files.iter().map(|f| (f.path.as_str(), f.blob.as_str())).collect()).unwrap_or_default();
    let _ = writeln!(w, "\n■ 内容");
    for f in snap {
        if f.path.contains('#') {
            let _ = writeln!(w, "  {}（受容した警告）", f.path);
            continue;
        }
        let cur = String::from_utf8_lossy(&std::fs::read(join(root, &f.path)).unwrap_or_default()).into_owned();
        match old.get(f.path.as_str()) {
            None => {
                let _ = writeln!(w, "  {}（{} 行。前回の確認に無いファイル）", f.path, cur.matches('\n').count());
            }
            Some(ob) if *ob == f.blob => {
                let _ = writeln!(w, "  {}（前回から変わっていない）", f.path);
            }
            Some(ob) => match gitx::show(root, ob) {
                None => {
                    let _ = writeln!(w, "  {}（変わった。前回の内容を git から取り出せないので、差分は示せない）", f.path);
                }
                Some(old_text) => {
                    let (d, add, del) = signoff::diff(&old_text, cur.trim_end_matches('\n'));
                    let _ = write!(w, "  {}（+{add} 行 / -{del} 行）\n{}", f.path, indent(&d));
                }
            },
        }
    }
}

fn indent(s: &str) -> String {
    s.trim_end_matches('\n').split('\n').map(|l| format!("    {l}\n")).collect()
}

fn touches(f: &Finding, files: &BTreeSet<&str>) -> bool {
    f.trace.iter().any(|t| {
        if let Some(i) = t.rfind(':')
            && files.contains(&t[..i])
        {
            return true;
        }
        files.contains(t.as_str())
    })
}

/// 受容に見直しの期限があれば、「（見直しの期限 2027-03-31）」を返す。無ければ空。
fn until_note(f: &Finding) -> String {
    if f.accepted_until.is_empty() { String::new() } else { format!("（見直しの期限 {}）", f.accepted_until) }
}

/// sdh accept：警告を、理由を付けて受け容れる。--until で、見直しの期限を付けられる。
/// 期限のある受容と、--until を付けたときは、受容済みの警告も受け容れ直せる（期限を延ばす・期限を付ける）。
pub fn cmd_accept(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("accept");
    fs.string("root", ".", "リポジトリの根")
        .string("law", "", "法則の ID（例：SPEC-BLUR）")
        .string("at", "", "指摘の位置（sdh check の結果の位置。例：spec/features/FEAT-0012.yaml:6）")
        .string("reason", "", "受け容れる理由（必須）")
        .string("until", "", "見直しの期限（YYYY-MM-DD。この日までは受容済み。過ぎると警告に戻る）。付けなければ期限なし");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let (law, at, reason, until) = (fs.str("law"), fs.str("at"), fs.str("reason"), fs.str("until"));
    if law.is_empty() || at.is_empty() || reason.trim().is_empty() {
        let _ = writeln!(io.stderr, "使い方: sdh accept --law <法則> --at <位置> --reason <理由> [--until <見直しの期限 YYYY-MM-DD>]");
        return EXIT_USAGE;
    }
    if !until.is_empty() {
        if !is_date(&until) {
            let _ = writeln!(io.stderr, "--until は YYYY-MM-DD の日付です: {until}");
            return EXIT_USAGE;
        }
        // 記録の日時（at）と同じく、受け容れる時点の時計を読む。判定（sdh check）は時計を読まない
        let today = today_local();
        if until < today {
            let _ = writeln!(io.stderr, "見直しの期限（--until {until}）が、今日（{today}）より前です");
            return EXIT_USAGE;
        }
    }
    if let Err(e) = (io.check_human)() {
        let _ = writeln!(io.stderr, "{e}");
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let r = match check::run(&root, VERSION) {
        Ok(r) => r,
        Err(e) => return report_err(io.stderr, &e),
    };
    let mut hits: Vec<&Finding> = vec![];
    for f in &r.findings {
        if f.law == law && first(&f.trace) == at {
            if f.severity == report::SEVERITY_ERROR {
                let _ = writeln!(io.stderr, "エラーは受け容れられません：{}", f.message);
                return EXIT_FAIL;
            }
            // 受容済みでも、期限のある受容と、期限を付けるときは、受け容れ直せる
            if !f.accepted || !f.accepted_until.is_empty() || !until.is_empty() {
                hits.push(f);
            }
        }
    }
    if hits.is_empty() {
        let _ = writeln!(io.stderr, "受け容れていない警告で、その法則と位置のものはありません（期限の無い受容に期限を付けるときは --until）");
        return EXIT_FAIL;
    }
    let Ok((s, _)) = spec::load(&root) else { return EXIT_USAGE };
    let file = match at.rfind(':') {
        Some(i) => &at[..i],
        None => at.as_str(),
    };
    let mut bundle = String::new();
    for b in signoff::all_bundles(&s) {
        let fs = signoff::files(&s, &b).unwrap_or_default();
        if bundle.is_empty() && fs.iter().any(|f| f == file) {
            bundle = b;
        }
    }
    if bundle.is_empty() {
        let _ = writeln!(io.stderr, "{file} が、どの工程の工程成果物にも入っていません");
        return EXIT_FAIL;
    }
    for f in &hits {
        let label = if f.accepted { format!("受容済み{}", until_note(f)) } else { "警告".to_string() };
        let _ = writeln!(io.stdout, "[{label}] {} {at} {}", f.law, f.message);
    }
    let term = if until.is_empty() { "見直しの期限なし".to_string() } else { format!("見直しの期限 {until}") };
    let _ = write!(io.stdout, "上の {} 件を受け容れます（{term}）。工程成果物 {bundle} の確認し直しが要ります。よいですか？ [y/N] ", hits.len());
    let _ = io.stdout.flush();
    if !read_answer(io) {
        let _ = writeln!(io.stdout, "やめました");
        return EXIT_FAIL;
    }
    let mut acc = match signoff::load_acceptances(&root) {
        Ok(a) => a,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let who = gitx::user_email(&root);
    // 受け容れ直すときは、同じ警告の前の受容を置き換える
    let renewed: BTreeSet<String> = hits.iter().map(|f| signoff::key(&f.law, &at, &f.message)).collect();
    acc.acceptances.retain(|a| !renewed.contains(&signoff::key(&a.law, &a.trace, &a.message)));
    for f in &hits {
        acc.acceptances.push(signoff::Acceptance {
            law: f.law.clone(),
            trace: at.clone(),
            message: f.message.clone(),
            reason: reason.clone(),
            bundle: bundle.clone(),
            by: who.clone(),
            at: now_rfc3339(),
            until: until.clone(),
        });
    }
    if let Err(e) = signoff::save_acceptances(&root, &mut acc) {
        let _ = writeln!(io.stderr, "{e}");
        return EXIT_USAGE;
    }
    let _ = writeln!(io.stdout, "記録しました：{}", signoff::ACCEPTANCES_PATH);
    EXIT_OK
}

/// sdh undo [-y]：いちばん新しい審査・承認（1 回の sdh examine・sdh approve が書いた記録）を取り消す（人の端末だけ）。
/// 記録は git の履歴にある前の記録に戻し（前が無ければ消す）、その確かめで残した「そのまま認めた」対処も消す。
/// 何度も実行すれば、新しい確かめから順に戻る。取り消せるのは、記録した本人だけ（ほかの人の承認を、書いた人が消せないように）。
pub fn cmd_undo(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("undo");
    fs.string("root", ".", "リポジトリの根").bool("y", YES_UNDO_USAGE).bool("yes", YES_UNDO_USAGE);
    let (yes_args, rest): (Vec<String>, Vec<String>) = args.iter().cloned().partition(|a| is_yes_flag(a));
    if !fs.parse(&rest, io.stderr) {
        return EXIT_USAGE;
    }
    let yes = !yes_args.is_empty() || fs.flag("y") || fs.flag("yes");
    if !fs.args().is_empty() {
        let _ = writeln!(io.stderr, "使い方: sdh undo [-y]（いちばん新しい審査・承認を取り消す）");
        return EXIT_USAGE;
    }
    if let Err(e) = (io.check_human)() {
        let _ = writeln!(io.stderr, "{e}");
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let plan = match signoff::plan_undo(&root) {
        Ok(Some(p)) => p,
        Ok(None) => {
            let _ = writeln!(io.stderr, "取り消す審査・承認の記録がありません");
            return EXIT_FAIL;
        }
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let who = crate::gitx::user_email(&root);
    if who.is_empty() {
        let _ = writeln!(io.stderr, "取り消す人が分かりません。git config user.email を設定してください");
        return EXIT_USAGE;
    }
    let day = |r: &Record| r.at.chars().take(10).collect::<String>();
    // AI の合議で書いた記録は、AI に任せた人（委任の by）が取り消せる
    let owner = if plan.by == signoff::PANEL_BY {
        signoff::load_delegations(&root).ok().and_then(|d| d.delegations.iter().rev().find(|d| signoff::not_after(&d.at, &plan.at)).map(|d| d.by.clone())).unwrap_or_default()
    } else {
        plan.by.clone()
    };
    if !owner.eq_ignore_ascii_case(&who) {
        let _ = writeln!(
            io.stderr,
            "いちばん新しい確認（{}・{}）は、あなた（{who}）の記録ではないので取り消せません。取り消せるのは、記録した本人だけです",
            plan.at, plan.by
        );
        return EXIT_FAIL;
    }
    let _ = writeln!(io.stdout, "いちばん新しい確認（{}・{}）を取り消します", plan.at, plan.by);
    for f in &plan.files {
        let what = format!("{} の{}", f.current.bundle, signoff::kind_text(&f.current.kind));
        let via = if f.current.via.is_empty() { String::new() } else { format!("（{} の確認にまとめたもの）", f.current.via) };
        match &f.previous {
            Some((_, p)) => {
                let _ = writeln!(io.stdout, "  - {}：{what}{via}を取り消し、前の記録（{}・{}）に復元する", f.path, day(p), p.by);
            }
            None => {
                let _ = writeln!(io.stdout, "  - {}：{what}{via}を取り消す（前の記録が無いので、記録を削除する）", f.path);
            }
        }
    }
    for (rel, n) in &plan.resolutions {
        let _ = writeln!(io.stdout, "  - {rel}：この確認で残した「そのまま認めた」{n} 件を削除する（次の確認で、また理由を聞く）");
    }
    if yes {
        let _ = writeln!(io.stdout, "\n取り消します（-y）");
    } else {
        let _ = write!(io.stdout, "\n取り消しますか？ [y/N] ");
        let _ = io.stdout.flush();
        if !read_answer(io) {
            let _ = writeln!(io.stdout, "やめました");
            return EXIT_FAIL;
        }
    }
    match signoff::apply_undo(&root, &plan) {
        Ok(done) => {
            let _ = writeln!(io.stdout, "取り消しました：{}（この変更をコミットしてください。続けて sdh undo を打てば、その前の確認も取り消せます）", done.join("・"));
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            EXIT_USAGE
        }
    }
}

/// sdh restart [<工程>] --reason <理由>：工程を一から見直す（人の端末だけ）。
/// 工程を省くと、直しの起点（いちばん前の有効でない工程）から見直す。その工程から後の確かめの回数は 0 に戻る。
/// 記録（審査・承認）は消さない。見直した工程から順に、工程ごとに確かめ直す（回数が 0 なので、まとめて確かめることはない）。
pub fn cmd_restart(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("restart");
    fs.string("root", ".", "リポジトリの根").string("reason", "", "見直す理由（必須）");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let reason = fs.str("reason");
    if fs.args().len() > 1 || reason.trim().is_empty() {
        let _ = writeln!(io.stderr, "使い方: sdh restart [<工程>（{}）] --reason <理由>", signoff::ORDER.join("・"));
        return EXIT_USAGE;
    }
    if let Err(e) = (io.check_human)() {
        let _ = writeln!(io.stderr, "{e}");
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let origin = signoff::origin(&s, VERSION);
    let from = match (fs.args().first(), &origin) {
        (Some(x), _) => x.clone(),
        (None, Some(o)) => o.clone(),
        (None, None) => {
            let _ = writeln!(io.stderr, "すべての工程が確認済みなので、直しの起点がありません。見直し始める工程を指定してください（sdh restart <工程> --reason <理由>）");
            return EXIT_USAGE;
        }
    };
    if let Err(e) = signoff::restart_stage(&from) {
        let _ = writeln!(io.stderr, "{e}");
        return EXIT_USAGE;
    }
    let who = gitx::user_email(&root);
    if who.is_empty() {
        let _ = writeln!(io.stderr, "見直す人が分かりません。git config user.email を設定してください");
        return EXIT_USAGE;
    }
    let mut r = match signoff::load_restarts(&root) {
        Ok(r) => r,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let i = signoff::order_index(&from).unwrap_or(0);
    let _ = writeln!(io.stdout, "工程を {from} から一から見直します（直しの起点：{}）", origin.as_deref().unwrap_or("なし"));
    for b in &signoff::ORDER[i..] {
        let _ = writeln!(io.stdout, "  {b}：これまで {} 回 → 0 回にする", signoff::rounds_used(&s, b));
    }
    let _ = writeln!(io.stdout, "審査・承認の記録は削除しません。{from} から順に、工程ごとに確認し直します");
    let _ = write!(io.stdout, "見直しますか？ [y/N] ");
    let _ = io.stdout.flush();
    if !read_answer(io) {
        let _ = writeln!(io.stdout, "やめました");
        return EXIT_FAIL;
    }
    r.format = signoff::RESTARTS_FORMAT.into();
    r.restarts.push(signoff::Restart { from, reason, by: who, at: now_rfc3339() });
    match signoff::save_restarts(&root, &r) {
        Ok(p) => {
            let _ = writeln!(io.stdout, "記録しました：{p}（この記録をコミットしてください）");
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            EXIT_USAGE
        }
    }
}

/// sdh status：工程のどこにいるか、審査・承認の状態、次にすべきことを出す。
pub fn cmd_status(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("status");
    fs.string("root", ".", "リポジトリの根");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let s = match spec::load(&root_of(&fs)) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let mut next = String::new();
    let mut next_bundle = String::new();
    // 前の工程の要らない承認（変更要求）。工程の順とは別に、いつでもできる
    let mut anytime: Vec<String> = vec![];
    // 一人で通した工程成果物（承認の工程で、審査の記録で有効になっているもの）と、一人で通せない理由
    let mut solo_done: Vec<String> = vec![];
    let mut solo_blocked: Vec<String> = vec![];
    // 審査・承認を AI の合議に任されているか（人が sdh delegate で記録した、1 回の作業の分）
    let delegated = signoff::active_delegation(&s);
    for b in signoff::all_bundles(&s) {
        let st = signoff::evaluate(&s, &b, VERSION);
        let tier = signoff::tier(&s, &b);
        if tier.policy {
            if st.status == signoff::VALID && st.kind == signoff::KIND_EXAMINATION {
                solo_done.push(b.clone());
            } else if st.status != signoff::VALID && !tier.solo() {
                solo_blocked.push(format!("{b}：{}", tier.reasons.join("／")));
            }
        }
        let label = match st.status.as_str() {
            signoff::VALID => "有効",
            signoff::STALE => "失効",
            _ => "まだ",
        };
        let mut line = format!("{b:<22} {}：{label}", signoff::kind_text(&st.kind));
        if st.status == signoff::STALE {
            line += &format!("（{}）", st.reason);
        }
        if signoff::order_index(&b).is_some() {
            line += &format!("　確認した回数：見直しの後 {} 回", signoff::rounds_used(&s, &b));
        }
        if st.status == signoff::VALID && st.record.as_ref().is_some_and(|r| r.by == signoff::PANEL_BY) {
            line += "　AI の合議で確認した";
        }
        let _ = writeln!(io.stdout, "{line}");
        if st.status == signoff::VALID {
            continue;
        }
        let item = if delegated.is_some() {
            format!("{b} の AI の合議（AI に任されています。AI が /sdh:sdh-run の中で sdh panel --from <票> {b} で記録する）")
        } else {
            format!("{b} の{}（sdh {} {b}）", signoff::kind_text(&st.kind), cmd_name(&st.kind))
        };
        if signoff::previous_bundle(&b).is_empty() && b.starts_with("change:") {
            anytime.push(item);
            continue;
        }
        if next.is_empty() {
            next = item;
            next_bundle = b.clone();
        }
    }
    if next.is_empty() && anytime.is_empty() {
        let _ = writeln!(io.stdout, "\n次にすること：すべての工程が確認済みです");
    } else if next.is_empty() {
        let _ = writeln!(io.stdout, "\n次にすること：{}", anytime.remove(0));
    } else {
        let _ = writeln!(io.stdout, "\n次にすること：{next}");
    }
    status_story(io.stdout, &s);
    // 前の版の、機能ごとの記録（feature-FEAT-0001.yaml など）は使わない。機能全部をまとめて確かめ直す
    let mut old: Vec<String> = vec![];
    for pat in ["spec/approvals/feature-*.yaml", "spec/approvals/verify-*.yaml", "spec/examinations/feature-*.yaml", "spec/examinations/verify-*.yaml"] {
        old.extend(crate::util::glob(&s.root, pat));
    }
    if !old.is_empty() {
        old.sort();
        let _ = writeln!(
            io.stdout,
            "前のバージョンの、機能ごとの審査・承認の記録は使いません（機能仕様と実装と検証は、機能全部をまとめて確認します。確認し直した後に削除してください）：{}",
            old.join("・")
        );
    }
    // 確かめの回数と重さ。次に確かめる工程について、前の工程をまとめられるか、見直しを提案するかを出す（決めるのは人）。
    // AI の合議に任されている間は、見直しを人に尋ねず、このまま確かめて進む
    if !next_bundle.is_empty() {
        status_rounds(io.stdout, &s, &next_bundle, delegated.is_some());
    }
    if !anytime.is_empty() {
        // 変更要求の承認は、工程の順と別にいつでもできる。中身（affects の要素）が変わると失効するので、仕様が固まってから打つと、やり直しが少ない。
        // 影響範囲に受入基準があれば、承認の前に受領証で通っていることを確かめるので、実装とテストの後になる
        let _ = writeln!(
            io.stdout,
            "工程の順と別に、いつでもできること（変更要求の承認。一人で通せるものは審査。仕様が確定してから打つと、やり直しが少ない。影響範囲に受入基準があれば、テストの受領証で通ってから）："
        );
        for a in &anytime {
            let _ = writeln!(io.stdout, "  {a}");
        }
    }
    // 一人で通す決まり（review.solo）があるときだけ、その様子を出す。後から不備の訂正が出た数は、決まりを緩めすぎていないかを見る材料
    if signoff::solo_policy(&s).is_some() {
        if !solo_blocked.is_empty() {
            let _ = writeln!(io.stdout, "一人で通せない工程成果物（書いた人以外の承認が要る理由）：");
            for x in &solo_blocked {
                let _ = writeln!(io.stdout, "  {x}");
            }
        }
        let mut corrected: Vec<String> = vec![];
        for b in &solo_done {
            let cs = signoff::corrections_on(&s, b, &signoff::files(&s, b).unwrap_or_default());
            if !cs.is_empty() {
                corrected.push(format!("{b}（{}）", cs.join("・")));
            }
        }
        let list = if solo_done.is_empty() { String::new() } else { format!("（{}）", solo_done.join("・")) };
        let _ = writeln!(io.stdout, "一人で通した工程成果物：{} 件{list}", solo_done.len());
        if !solo_done.is_empty() {
            let list = if corrected.is_empty() { String::new() } else { format!("：{}", corrected.join("、")) };
            let _ = writeln!(io.stdout, "  うち、不備の訂正（cause: correction）の変更要求が出ているもの：{} 件{list}", corrected.len());
        }
    }
    // 不備の訂正（cause: correction）の集中。数えるだけで、兆しかどうかは人が決める（sdh-observe が観測記録にまとめる）
    let cor = crate::impact::corrections(&s);
    if !cor.changes.is_empty() {
        let _ = writeln!(io.stdout, "不備の訂正（cause: correction）の変更要求：{} 件（{}）", cor.changes.len(), cor.changes.join("・"));
        let steps: Vec<String> = cor.by_step.iter().map(|(st, n)| format!("{} {n} 件", st.label())).collect();
        let _ = writeln!(io.stdout, "  工程ごと：{}", if steps.is_empty() { "（なし）".to_string() } else { steps.join("、") });
        let els: Vec<String> = cor.by_element.iter().map(|(e, n)| format!("{e} {n} 件")).collect();
        let _ = writeln!(io.stdout, "  要素ごと：{}", els.join("、"));
        if cor.without_cause > 0 {
            let _ = writeln!(io.stdout, "  原因の種類（cause）が無い変更要求 {} 件は、数えていません", cor.without_cause);
        }
    }
    let scripts = show::script_gaps(&s);
    if !scripts.is_empty() {
        let _ = writeln!(io.stdout, "解説の台本を書く・書き直す必要があるもの（AI に /sdh:sdh-run で頼むと書く。sdh explain --check <工程成果物> で詳しく見られる）：");
        for (b, why) in &scripts {
            let _ = writeln!(io.stdout, "  {b}：{why}（{}）", show::script_path(&s.root, b).display());
        }
    }
    let audio = show::tracked_audio(&s.root);
    if let Some(first) = audio.first() {
        let _ = writeln!(io.stdout, "git に入っている音声：{} 件（{first} など）。音声は台本から作り直せるので、git に入れません（git rm --cached で外す。手元のファイルは残る）", audio.len());
    }
    let loose = show::untracked_scripts(&s.root);
    if !loose.is_empty() {
        let _ = writeln!(io.stdout, "git に入っていない解説の台本（台本はコミットして残す）：");
        for (p, why) in &loose {
            let _ = writeln!(io.stdout, "  {p}：{why}");
        }
    }
    let unclaimed = unclaimed_observations(&s);
    if !unclaimed.is_empty() {
        let _ = writeln!(
            io.stdout,
            "どの変更要求の出典（sources）にもなっていない観測記録（通しの約束・不変条件・法則に関わるものが先。直す（修復）か、仕様を変える（変更要求）かは、AI に /sdh:sdh-run で頼むと切り分ける）："
        );
        for u in &unclaimed {
            let _ = writeln!(io.stdout, "  {u}");
        }
    }
    EXIT_OK
}

/// ストーリー・審査と承認の任せ方・デモの様子を出す。
fn status_story(w: &mut dyn Write, s: &Spec) {
    let ds = signoff::load_delegations(&s.root).unwrap_or_default();
    match signoff::delegation_state(s) {
        signoff::DelegationState::Active(i) => {
            let d = &ds.delegations[i];
            let until = match signoff::final_bundle(s, d) {
                Some(b) => b,
                None => format!("ストーリー {} の変更要求", d.story),
            };
            let _ = writeln!(w, "審査・承認の任せ方：AI の合議（賛成派 2・中立 1・反対派 2 の多数決）に任されています（ストーリー {}。{until} を確認するまでの 1 回。任せた人 {}。やめるときは sdh delegate --revoke）", d.story, d.by);
        }
        signoff::DelegationState::Used(i, _) => {
            let _ = writeln!(w, "審査・承認の任せ方：人が都度行う（前の作業（ストーリー {}）の委任は使い終わりました。次の作業を AI に任せるかは、始めるときに人が決めます）", ds.delegations[i].story);
        }
        _ => {
            let _ = writeln!(w, "審査・承認の任せ方：人が都度行う");
        }
    }
    if !s.stories.is_empty() {
        let ids: Vec<&str> = s.stories.iter().map(|x| x.value.id.as_str()).collect();
        let _ = writeln!(w, "ストーリー：{} 件（{}。関連は sdh story tree で見られる）", ids.len(), ids.join("・"));
    }
    // デモ：実装と検証が済んだら製品のデモと、機能につながるストーリーごとのデモ。変更要求の承認が済んだら、その変更点のデモ
    let mut demos: Vec<String> = vec![];
    if !s.features.is_empty() && signoff::evaluate(s, "verify", VERSION).status == signoff::VALID {
        if super::democmd::existing_product_script(&s.root).is_none() {
            demos.push(format!("製品のデモがまだありません（{}）", super::democmd::product_script()));
        }
        for st in &s.stories {
            let id = &st.value.id;
            let script = super::democmd::story_script(id);
            if s.features.iter().any(|f| f.value.stories.contains(id)) && !join(&s.root, &script).exists() {
                demos.push(format!("{id} のストーリーのデモがまだありません（{script}）"));
            }
        }
    }
    for c in &s.changes {
        let b = format!("change:{}", c.value.id);
        let script = super::democmd::change_script(&c.value.id);
        if signoff::evaluate(s, &b, VERSION).status == signoff::VALID && !join(&s.root, &script).exists() {
            demos.push(format!("{} の変更点のデモがまだありません（{script}）", c.value.id));
        }
    }
    demos.extend(super::democmd::demo_problems(s));
    if !demos.is_empty() {
        let _ = writeln!(w, "デモ（AI に /sdh:sdh-run で頼むと作る）：");
        for d in &demos {
            let _ = writeln!(w, "  {d}");
        }
    }
}

/// 次に確かめる工程成果物について、まとめられる前の工程と、見直しの提案を出す。
/// 次に確かめるのは、いちばん前の有効でない工程。その工程の回数が目安に達していれば、後の工程の確かめにまとめられる。
/// AI の合議に任されている（delegated）ときは、目安を超えても人に尋ねず、このまま確かめて進むと出す。
fn status_rounds(w: &mut dyn Write, s: &Spec, next: &str, delegated: bool) {
    if signoff::order_index(next).is_none() {
        return;
    }
    let l = signoff::limits(s);
    let used = signoff::rounds_used(s, next);
    // まとめ先：今進めている工程。next より後で、まだ確かめの記録が無い最初の工程（すべてに記録があれば最後の工程）
    let all = signoff::all_bundles(s);
    let later: Vec<&String> = all.iter().filter(|b| signoff::order_index(b).is_some_and(|i| i > signoff::order_index(next).unwrap_or(0))).collect();
    let target = later.iter().find(|b| signoff::latest_record(&s.root, b).is_none()).or(later.last());
    let foldable = l.rounds > 0 && used >= l.rounds;
    if foldable && let Some(target) = target {
        let fold = signoff::plan_fold(s, target, VERSION).unwrap_or_default();
        let _ = writeln!(
            w,
            "確認の回数：{next} は見直しの後 {used} 回確認しています（目安 {} 回）。{next} の修正は、{target} の確認にまとめられます（sdh approve|examine {target}）。{next} を {} 回目として確認することもできます",
            l.rounds,
            used + 1
        );
        print_proposal(w, s, target, &fold, delegated);
        return;
    }
    print_proposal(w, s, next, &[], delegated);
}

fn print_proposal(w: &mut dyn Write, s: &Spec, bundle: &str, fold: &[String], delegated: bool) {
    let p = signoff::propose(s, bundle, fold);
    if p.over.is_empty() {
        return;
    }
    let from = signoff::origin(s, VERSION).unwrap_or_else(|| bundle.to_string());
    if delegated {
        // 任されている間は、人に見直しを尋ねて止まらない。見直したい人は、委任をやめてから見直す
        let _ = writeln!(w, "確認の目安を超えています（{bundle} の確認）。AI の合議に任されているので、見直さずにこのまま確認して進みます：");
        for o in &p.over {
            let _ = writeln!(w, "  - {o}");
        }
        let _ = writeln!(w, "  人が見直したいときは：sdh delegate --revoke でやめてから sdh restart {from} --reason <理由>");
        return;
    }
    let _ = writeln!(w, "見直しの提案（{bundle} の確認が、目安を超えています。見直すかどうかは人が決めます）：");
    for o in &p.over {
        let _ = writeln!(w, "  - {o}");
    }
    let _ = writeln!(w, "  工程を一から見直すなら：sdh restart {from} --reason <理由>（直しの起点は {from}。別の工程からも始められる。その工程から後の回数は 0 になる）");
}

/// どの変更要求の出典（sources）にも無い観測記録を、1 件 1 行にして返す。
/// 通しの約束（流れの end_to_end）・不変条件（集約の invariants）・法則（laws.yaml）に関わる（relates_to に挙げた）ものを先に並べ、
/// その中は ID の番号の順にする。入力は仕様だけなので、同じ仕様なら同じ一覧になる。
fn unclaimed_observations(s: &Spec) -> Vec<String> {
    // 関わると先に並べる要素の ID と、その種類の呼び名
    let mut heavy: BTreeMap<&str, &str> = BTreeMap::new();
    for e in s.flows.iter().flat_map(|f| &f.value.end_to_end) {
        heavy.insert(&e.id, "通しの約束");
    }
    for i in s.models.iter().flat_map(|m| &m.value.aggregates).flat_map(|a| &a.invariants) {
        heavy.insert(&i.id, "不変条件");
    }
    for l in s.laws.iter().flat_map(|l| &l.value.laws) {
        heavy.insert(&l.id, "法則");
    }
    let claimed: BTreeSet<&str> = s.changes.iter().flat_map(|c| &c.value.sources).map(String::as_str).collect();
    let mut rows: Vec<(bool, u64, &str, String)> = vec![];
    for o in &s.observations {
        let ob = &o.value;
        // ID の無い観測記録は、変更要求から指せない。形の誤りとして sdh check が出すので、ここでは場所で示す
        let name = if ob.id.is_empty() { o.path.as_str() } else { ob.id.as_str() };
        if claimed.contains(ob.id.as_str()) && !ob.id.is_empty() {
            continue;
        }
        let mut hits: Vec<String> = vec![];
        for r in &ob.relates_to {
            if let Some(kind) = heavy.get(r.as_str()) {
                let hit = format!("{kind} {r}");
                if !hits.contains(&hit) {
                    hits.push(hit);
                }
            }
        }
        let mut line = format!("{name} {}", ob.title);
        if !hits.is_empty() {
            line += &format!("（{} に関わる）", hits.join("・"));
        }
        let number = ob.id.rsplit('-').next().and_then(|n| n.parse().ok()).unwrap_or(u64::MAX);
        rows.push((hits.is_empty(), number, name, line));
    }
    rows.sort();
    rows.into_iter().map(|r| r.3).collect()
}

/// sdh review [--from <結果のファイル>] <工程成果物>：AI レビュアーの結果を、今の中身のハッシュ値と一緒に記録する。
/// --from を付けなければ、今の記録が、一人で通す条件を満たしているかを出す。AI のセッションから実行してよい（受領証と同じ）。
/// sdh resolve：要判断事項に、直して対処したことを残す（spec/resolutions/<工程成果物>.yaml）。
/// 項目を指定しなければ、今の項目と、その鍵・前の対処を出す。そのままでよいと決めたことは、人が審査・承認のときに残す。
pub fn cmd_resolve(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("resolve");
    fs.string("root", ".", "リポジトリの根").string("note", "", "何をどう直したか（項目を指定するときは必須）");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let usage = "使い方: sdh resolve [--note <何をどう直したか>] <工程成果物> [<番号|鍵>]（項目を指すときは --note が要る。番号は要判断事項の一覧の「決めること」の番号。鍵は 規則:場所）";
    if fs.args().is_empty() || fs.args().len() > 2 {
        let _ = writeln!(io.stderr, "{usage}");
        return EXIT_USAGE;
    }
    let bundle = fs.args()[0].clone();
    if let Err(e) = signoff::parse(&bundle) {
        let _ = writeln!(io.stderr, "{e}");
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let v = match show::build(&s, &bundle) {
        Ok(v) => v,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let past = match signoff::load_resolutions(&root, &bundle) {
        Ok(r) => r,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    if fs.args().len() == 1 {
        if v.questions.is_empty() {
            let _ = writeln!(io.stdout, "{bundle} の要判断事項の一覧に、決めることはありません");
        }
        for (i, q) in v.questions.iter().enumerate() {
            let key = signoff::resolution_key(q.rule, &q.target);
            let _ = writeln!(io.stdout, "決めること {}　{key}\n  {}", i + 1, q.title);
            for r in past.of(&key) {
                let _ = writeln!(io.stdout, "  前の対処：{}（{}・{}）{}", signoff::how_text(&r.how), r.at.chars().take(10).collect::<String>(), r.by, if r.note.is_empty() { String::new() } else { format!("：{}", r.note) });
            }
        }
        return EXIT_OK;
    }
    let pick = &fs.args()[1];
    // 番号は今の要判断事項。鍵は、直して一覧から消えた要判断事項も指せる（直した後に残すとき）
    let (rule, target, title, gone) = match pick.parse::<usize>() {
        Ok(n) if n >= 1 && n <= v.questions.len() => {
            let q = &v.questions[n - 1];
            (q.rule.to_string(), q.target.clone(), q.title.clone(), false)
        }
        Ok(_) => {
            let _ = writeln!(io.stderr, "{bundle} で決めることは {} 件です（sdh resolve {bundle} で一覧）", v.questions.len());
            return EXIT_USAGE;
        }
        Err(_) => match v.questions.iter().find(|q| signoff::resolution_key(q.rule, &q.target) == *pick) {
            Some(q) => (q.rule.to_string(), q.target.clone(), q.title.clone(), false),
            None => {
                let ok = regex::Regex::new(r"^[A-Z]+[0-9]+:[^\s:]+$").expect("正規表現").is_match(pick);
                if !ok {
                    let _ = writeln!(io.stderr, "{pick} は項目の番号でも鍵（規則:場所。例 F4:field-reader-go）でもありません（sdh resolve {bundle} で一覧）");
                    return EXIT_USAGE;
                }
                let (r, t) = pick.split_once(':').unwrap_or_default();
                let title = past.of(pick).last().map(|x| x.title.clone()).unwrap_or_default();
                (r.to_string(), t.to_string(), title, true)
            }
        },
    };
    let note = fs.str("note").trim().to_string();
    if note.is_empty() {
        let _ = writeln!(io.stderr, "--note に、何をどう直したかを書いてください");
        return EXIT_USAGE;
    }
    let who = gitx::user_email(&root);
    let r = signoff::Resolution {
        key: signoff::resolution_key(&rule, &target),
        rule,
        title,
        how: signoff::HOW_FIXED.into(),
        note,
        by: who,
        at: now_rfc3339(),
        via: "resolve".into(),
    };
    let key = r.key.clone();
    match signoff::add_resolutions(&s, &bundle, vec![r]) {
        Ok(path) => {
            let gone = if gone { "。今の要判断事項の一覧には無い項目なので、直して消えた項目として残しました" } else { "" };
            let _ = writeln!(io.stdout, "記録しました：{path}（{key} を直した{gone}。この記録をコミットしてください）");
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            EXIT_USAGE
        }
    }
}

pub fn cmd_review(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("review");
    fs.string("root", ".", "リポジトリの根").string("from", "", "AI レビュアーの結果を書いた YAML のファイル（reviews: レビュアーごとの、直さずに残した指摘）");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    if fs.args().len() != 1 {
        let _ = writeln!(io.stderr, "使い方: sdh review [--from <結果のファイル>] <工程成果物>（model・feature:<ID>・verify:<ID>・change:<ID>）");
        return EXIT_USAGE;
    }
    let bundle = fs.args()[0].clone();
    let st = match signoff::parse(&bundle) {
        Ok((st, _)) => st,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    if signoff::required_reviewers(st.name).is_empty() {
        let _ = writeln!(io.stderr, "工程成果物 {bundle} には、AI レビューの記録は要りません（記録するのは model・feature・verify・change）");
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let from = fs.str("from");
    if !from.is_empty() {
        let src = match std::fs::read_to_string(&from) {
            Ok(x) => x,
            Err(e) => {
                let _ = writeln!(io.stderr, "{from} を読めません: {e}");
                return EXIT_USAGE;
            }
        };
        let input: signoff::ReviewInput = match crate::yaml::from_str(&src) {
            Ok(x) => x,
            Err(e) => {
                let _ = writeln!(io.stderr, "{from} を読めません: {e}");
                return EXIT_USAGE;
            }
        };
        match signoff::record_review(&s, &bundle, input, VERSION, &now_rfc3339()) {
            Ok((path, rec)) => {
                let _ = writeln!(io.stdout, "記録しました：{path}（{} 回目。この記録をコミットしてください）", rec.round);
            }
            Err(e) => {
                let _ = writeln!(io.stderr, "{e}");
                return EXIT_USAGE;
            }
        }
    }
    let ps = signoff::review_problems(&s, &bundle);
    for p in &ps {
        let _ = writeln!(io.stdout, "[未了] {p}");
    }
    let tier = signoff::tier(&s, &bundle);
    if tier.policy && !tier.solo() {
        let _ = writeln!(io.stdout, "{bundle} は、一人では通せません（書いた人以外の承認が要る）：");
        for r in &tier.reasons {
            let _ = writeln!(io.stdout, "  - {r}");
        }
    }
    if !ps.is_empty() {
        return EXIT_FAIL;
    }
    let _ = writeln!(io.stdout, "{bundle} の AI レビューの記録に問題はありません");
    EXIT_OK
}

/// sdh attest：テストを実行して、受領証を残す。
/// 受入基準ごとの合否は、標準出力の go test -json・cargo test の出力か、JUnit の XML（--junit で場所を指定）から読む。
/// Java・Python・TypeScript は JUnit の XML で受け取る。NetCOBOL のテストは Go で書く。
pub fn cmd_attest(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("attest");
    // 後ろの引数はテストのコマンドなので、その中の -json などをオプションとして読まない。
    fs.stop_at_first_arg();
    fs.string("root", ".", "リポジトリの根")
        .multi("junit", "テストのコマンドが書く JUnit の XML の場所（リポジトリの根からの相対。* を使える。何度でも書ける）")
        .multi("coverage", "カバレッジのファイル（Go の coverprofile・LCOV・Cobertura・JaCoCo の XML。テストのコマンドの後に読む。何度でも書ける）")
        .multi("lint", "静的解析の結果のファイル（SARIF・go vet -json・cargo clippy --message-format=json・ESLint の JSON。テストのコマンドの後に読む。何度でも書ける）");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let command: Vec<String> = fs.args().to_vec();
    let junit = fs.multi_values("junit");
    let coverage_files = fs.multi_values("coverage");
    let lint_files = fs.multi_values("lint");
    if command.is_empty() {
        let _ = writeln!(io.stderr, "使い方: sdh attest [--root <パス>] [--junit <XML の場所>]... -- <テストのコマンド>");
        let _ = writeln!(io.stderr, "  例：sdh attest -- go test -json ./...");
        let _ = writeln!(io.stderr, "  例：sdh attest -- cargo test");
        let _ = writeln!(io.stderr, "  例：sdh attest --junit 'target/surefire-reports/*.xml' -- mvn -q test");
        let _ = writeln!(io.stderr, "  例：sdh attest --junit report.xml -- pytest --junitxml=report.xml");
        let _ = writeln!(io.stderr, "  例：sdh attest --coverage cover.out --lint vet.json -- sh -c 'go vet -json ./... 2> vet.json; go test -json -coverprofile=cover.out ./...'");
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let facts = match check::observe(&root, VERSION) {
        Ok((f, _)) => f,
        Err(e) => return report_err(io.stderr, &e),
    };
    let Ok((s, _)) = spec::load(&root) else { return EXIT_USAGE };
    let acs: Vec<String> = s.features.iter().flat_map(|f| f.value.acceptance.iter().map(|a| a.id.clone())).collect();
    let refs = attest::test_refs(&facts, &acs);
    // この実行の後に書かれた XML だけを読む。ファイルの時刻が秒単位の環境でも読めるよう、秒に切り捨てた時刻を基点にする
    let started = truncate_to_second(std::time::SystemTime::now());
    let out = match Command::new(&command[0]).args(&command[1..]).current_dir(&root).stdin(Stdio::null()).output() {
        Ok(o) => {
            let _ = io.stderr.write_all(&o.stderr);
            o
        }
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let code = out.status.code().unwrap_or(1);
    // 標準出力の go test -json・cargo test と、--junit の XML を読み、合わせる（バックエンドとフロントエンドを 1 回で確かめるため）
    // 合格の根拠：テストが出力した文
    let mut evidence = attest::evidence_go(&out.stdout);
    evidence.extend(attest::evidence_cargo(&out.stdout));
    let mut tests = attest::go_test_json(&out.stdout);
    let mut readers: Vec<&str> = vec![];
    if !tests.is_empty() {
        readers.push("go-test-json");
    }
    let cargo = attest::cargo_test(&out.stdout);
    if !cargo.is_empty() {
        readers.push("cargo-test");
        tests.extend(cargo);
    }
    let mut reports = vec![];
    if !junit.is_empty() {
        let (jt, reps) = match attest::read_junit_files(&root, &junit, started) {
            Ok(x) => x,
            Err(e) => {
                let _ = writeln!(io.stderr, "{e}");
                return EXIT_USAGE;
            }
        };
        for r in &reps {
            if let Ok(b) = std::fs::read(root.join(r)) {
                evidence.extend(attest::evidence_junit(&b));
            }
        }
        reports = reps;
        if reports.is_empty() {
            let _ = writeln!(
                io.stderr,
                "テストの実行の後に書かれた JUnit の XML が、{} にありません。テストのコマンドが XML を書くか、場所が合っているかを確認してください",
                junit.join("・")
            );
        }
        if !jt.is_empty() {
            readers.push("junit-xml");
        }
        tests.extend(jt);
    }
    let mut reader = readers.join("+");
    if tests.is_empty() {
        reader = "none".into();
        if junit.is_empty() {
            let _ = writeln!(
                io.stderr,
                "テストごとの結果を読めませんでした（go test -json・cargo test の出力ではない）。それ以外のテストは、--junit で JUnit の XML の場所を渡してください。受入基準ごとの合否は not_run になります"
            );
        }
    }
    // カバレッジと静的解析（テストのコマンドが書いたファイルを読む）
    let mut coverage: Option<attest::Coverage> = None;
    for f in &coverage_files {
        match std::fs::read_to_string(root.join(f)).map_err(|e| e.to_string()).and_then(|t| attest::parse_coverage(&root, &t)) {
            Ok(c) => coverage.get_or_insert_with(Default::default).merge(c),
            Err(e) => {
                let _ = writeln!(io.stderr, "カバレッジ {f} を読めません：{e}");
            }
        }
    }
    let mut lint: Option<attest::Lint> = None;
    for f in &lint_files {
        match std::fs::read_to_string(root.join(f)).map_err(|e| e.to_string()).and_then(|t| attest::parse_lint(&root, &t)) {
            Ok(l) => lint.get_or_insert_with(Default::default).merge(l),
            Err(e) => {
                let _ = writeln!(io.stderr, "静的解析の結果 {f} を読めません：{e}");
            }
        }
    }
    let srcs = attest::sources(&refs, &tests);
    let commit = gitx::head(&root);
    // 記録・解説・デモの変更はテストの結果を変えないので数えない（find_receipt と同じ決まり。sdh attest を 2 回実行したときの、1 回目の受領証も）
    let uncommitted: Vec<String> = gitx::uncommitted(&root).into_iter().filter(|f| !attest::record_path(f)).collect();
    let dirty = !uncommitted.is_empty();
    let rec = attest::Receipt {
        format: "sdh/attest@1".into(),
        commit,
        dirty,
        command: command.clone(),
        exit_code: code,
        at: now_rfc3339(),
        tool_version: VERSION.into(),
        reader,
        results: attest::results(&acs, &refs, &tests),
        links: attest::links(&acs, &refs, &tests),
        tests,
        reports,
        env: format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH),
        evidence: {
            // 受入基準に結び付いたテストの出力だけを残す（受領証を大きくしないため）
            evidence.into_iter().filter(|(k, _)| srcs.contains_key(k)).collect()
        },
        sources: srcs,
        coverage,
        lint,
    };
    let path = match attest::save(&root, &rec) {
        Ok(p) => p,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let count = |v: &str| rec.results.values().filter(|x| *x == v).count();
    let (pass, fail, not_run) = (count("pass"), count("fail"), count("not_run"));
    if rec.dirty {
        let more = if uncommitted.len() > 5 { format!(" ほか {} 件", uncommitted.len() - 5) } else { String::new() };
        let _ = writeln!(
            io.stdout,
            "[注意] コミットしていない変更があるので、この受領証は承認と照合には使えません。コミットしてから、sdh attest をやり直してください：{}{more}",
            uncommitted.iter().take(5).cloned().collect::<Vec<_>>().join("、")
        );
    }
    let _ = writeln!(io.stdout, "受領証：{path}（受入基準 {} 件：pass {pass}、fail {fail}、not_run {not_run}）", rec.results.len());
    let with_ev = rec.results.keys().filter(|ac| rec.has_evidence(ac)).count();
    let _ = writeln!(io.stdout, "  合格の根拠（テストが出力した、確認した値）：受入基準 {} 件のうち {with_ev} 件", rec.results.len());
    match &rec.coverage {
        Some(c) => {
            let (a, b) = c.total();
            let _ = writeln!(io.stdout, "  カバレッジ：{:.1}%（{a} / {b} {}。{}）", if b == 0 { 0.0 } else { a as f64 * 100.0 / b as f64 }, c.unit, c.format);
        }
        None => {
            let _ = writeln!(io.stdout, "  カバレッジ：記録していません（--coverage でカバレッジのファイルを渡す）");
        }
    }
    match &rec.lint {
        Some(l) => {
            let _ = writeln!(io.stdout, "  静的解析：{}。指摘 {} 件", l.tools.join("・"), l.findings.len());
        }
        None => {
            let _ = writeln!(io.stdout, "  静的解析：記録していません（--lint で静的解析の結果のファイルを渡す）");
        }
    }
    for (ac, v) in &rec.results {
        if v != "pass" {
            let _ = writeln!(io.stdout, "  {ac}：{v}");
        }
    }
    if code != 0 || fail > 0 { EXIT_FAIL } else { EXIT_OK }
}

fn truncate_to_second(t: std::time::SystemTime) -> std::time::SystemTime {
    match t.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => std::time::UNIX_EPOCH + std::time::Duration::from_secs(d.as_secs()),
        Err(_) => t,
    }
}

fn git_fn(root: &Path) -> impl Fn(&[&str]) -> Result<String, String> + '_ {
    move |args: &[&str]| gitx::run(root, args)
}

/// 実装と検証の承認・変更要求の承認の前に、テストの受領証で、受入基準（acs）がすべて通っているかを確かめる。
/// 受領証は、今のコミットか、その後に記録（受領証・審査・承認）しか足していないコミットのものを使う。
/// 受領証をコミットすると、コミットの ID が変わるため。
/// scope は、通っていない受入基準を示す文の前に付ける言葉（どの範囲の受入基準かを示す。verify では空）。
fn receipt_problem(root: &Path, acs: &[String], scope: &str) -> String {
    let git = git_fn(root);
    let (rc, _) = match attest::find_receipt(root, &git) {
        Ok(x) => x,
        Err(e) => return e,
    };
    if rc.dirty {
        return "受領証は、コミットしていない変更がある状態で作られています。コミットしてから sdh attest をやり直してください".into();
    }
    let bad: Vec<String> = acs
        .iter()
        .filter(|ac| rc.results.get(*ac).map(String::as_str) != Some("pass"))
        .map(|ac| format!("{ac}：{}", or_dash(rc.results.get(ac).map(String::as_str).unwrap_or(""))))
        .collect();
    if !bad.is_empty() {
        if !scope.is_empty() {
            return format!("{scope}受領証で通っていないものがあります：{}", bad.join("、"));
        }
        return format!("受領証で、通っていない受入基準があります：{}", bad.join("、"));
    }
    String::new()
}

fn or_dash(s: &str) -> &str {
    if s.is_empty() { "結果なし" } else { s }
}

/// sdh recheck：CI で、受領証のテストの一部を決まった種で選んで再実行し、結果が受領証と一致するかを確かめる。
pub fn cmd_recheck(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("recheck");
    fs.string("root", ".", "リポジトリの根").int("n", 10, "再実行するテストの数");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let git = git_fn(&root);
    let (rc, commit) = match attest::find_receipt(&root, &git) {
        Ok(x) => x,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_FAIL;
        }
    };
    if rc.dirty {
        let _ = writeln!(io.stdout, "受領証は、コミットしていない変更がある状態で作られています。照合に使えません");
        return EXIT_FAIL;
    }
    let names: Vec<String> = rc.tests.iter().filter(|(t, st)| (*st == "pass" || *st == "fail") && attest::rerunnable(&rc.command, t)).map(|(t, _)| t.clone()).collect();
    if names.is_empty() {
        let _ = writeln!(io.stdout, "受領証に、再実行できるテストの結果がありません");
        return EXIT_FAIL;
    }
    let picked = attest::pick(&names, &commit, fs.int_value("n").max(0) as usize);
    let Some(cmdline) = attest::run_filter(&rc.command, &picked) else {
        let _ = writeln!(
            io.stdout,
            "受領証のコマンド（{}）は go test・cargo test ではないので、再実行できません（再実行できるのは go test と cargo test だけ）",
            rc.command.join(" ")
        );
        return EXIT_FAIL;
    };
    // 落ちたテストがあれば終了コードは 0 でない。結果は出力で照合する
    let out = Command::new(&cmdline[0]).args(&cmdline[1..]).current_dir(&root).stdin(Stdio::null()).output();
    let stdout = match out {
        Ok(o) => {
            let _ = io.stderr.write_all(&o.stderr);
            o.stdout
        }
        Err(_) => vec![],
    };
    let got = attest::rerun_results(&cmdline, &stdout);
    let bad: Vec<String> = picked
        .iter()
        .filter(|t| got.get(*t) != rc.tests.get(*t))
        .map(|t| {
            format!(
                "{t}（受領証：{}、再実行：{}）",
                rc.tests.get(t).map(String::as_str).unwrap_or(""),
                or_dash(got.get(t).map(String::as_str).unwrap_or(""))
            )
        })
        .collect();
    if !bad.is_empty() {
        let _ = writeln!(io.stdout, "受領証と再実行の結果が合いません：{}", bad.join("、"));
        return EXIT_FAIL;
    }
    let _ = writeln!(io.stdout, "受領証（{commit}）のテスト {} 件のうち {} 件を再実行し、結果が一致しました", names.len(), picked.len());
    EXIT_OK
}

/// sdh ci signoffs：CI で、範囲の中で足された審査・承認の記録を確かめる。
/// GitHub Actions の中では、確かめる範囲をイベントから取り、結果を注記として出す（forge）。
pub fn cmd_ci(args: &[String], io: &mut Io) -> i32 {
    if args.first().map(String::as_str) != Some("signoffs") {
        let _ = writeln!(io.stderr, "使い方: sdh ci signoffs [--root <パス>] [--base <基点>] [--head <先端>]");
        return EXIT_USAGE;
    }
    let mut fs = Flags::new("ci signoffs");
    fs.string("root", ".", "リポジトリの根")
        .string("base", "", "確認する範囲の基点（省略すると、GitHub Actions ではイベントから取る。それ以外では全履歴）")
        .string("head", "HEAD", "確認する範囲の先端");
    if !fs.parse(&args[1..], io.stderr) {
        return EXIT_USAGE;
    }
    let (mut base, mut head) = (fs.str("base"), fs.str("head"));
    if base.is_empty() && forge::detected() {
        match forge::range() {
            Ok(r) => {
                if !r.head.is_empty() {
                    head = r.head.clone();
                }
                base = r.base_in(&git_fn(&root_of(&fs)));
            }
            Err(e) => {
                let _ = writeln!(io.stderr, "{e}");
                return EXIT_USAGE;
            }
        }
    }
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let git = git_fn(&root);
    let problems = signoff::check_records(&s, &git, &base, &head, VERSION);
    for p in &problems {
        if forge::detected() {
            // 注記のパスは、リポジトリの最上位から
            let file = if p.file.is_empty() { String::new() } else { format!("{}{}", gitx::prefix(&git), p.file) };
            forge::annotate(io.stdout, "error", &file, 0, &p.message);
        } else {
            let _ = writeln!(io.stdout, "[エラー] {}  {}", p.file, p.message);
        }
    }
    if !problems.is_empty() {
        return EXIT_FAIL;
    }
    let _ = writeln!(io.stdout, "審査・承認の記録に問題はありません");
    EXIT_OK
}

/// sdh delegate：この作業（1 サイクル）の審査・承認を、AI の合議に任せる（人の端末だけ。04 の「AI に任せる」）。
/// --story でストーリーを指す。--change を付けると変更要求の作業（そのストーリーの変更要求を確かめるまで）、
/// 付けなければ新しく作る・機能を足す作業（実装と検証を確かめるまで）。--revoke で、任せるのをやめる。
pub fn cmd_delegate(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("delegate");
    fs.string("root", ".", "リポジトリの根")
        .string("story", "", "任せる作業のもとになったストーリーの ID（STORY-…）")
        .bool("change", "変更要求の作業として任せる（そのストーリーの変更要求を確認するまで）。付けなければ、実装と検証を確認するまで")
        .bool("revoke", "任せるのをやめる（この後の審査・承認は、人が都度行う）");
    let (yes_args, rest): (Vec<String>, Vec<String>) = args.iter().cloned().partition(|a| is_yes_flag(a));
    if !fs.parse(&rest, io.stderr) {
        return EXIT_USAGE;
    }
    let yes = !yes_args.is_empty();
    if let Err(e) = (io.check_human)() {
        let _ = writeln!(io.stderr, "{e}");
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let mut ds = match signoff::load_delegations(&root) {
        Ok(d) => d,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let who = gitx::user_email(&root);
    if who.is_empty() {
        let _ = writeln!(io.stderr, "任せた人が分かりません。git config user.email を設定してください");
        return EXIT_USAGE;
    }
    let state = signoff::delegation_state(&s);
    if fs.flag("revoke") {
        let signoff::DelegationState::Active(i) = state else {
            let _ = writeln!(io.stderr, "今、AI に任せている作業はありません");
            return EXIT_FAIL;
        };
        let _ = writeln!(io.stdout, "ストーリー {} の作業を AI に任せるのをやめます。この後の審査・承認は、人が都度行います", ds.delegations[i].story);
        if !yes {
            let _ = write!(io.stdout, "やめますか？ [y/N] ");
            let _ = io.stdout.flush();
            if !read_answer(io) {
                let _ = writeln!(io.stdout, "やめませんでした");
                return EXIT_FAIL;
            }
        }
        ds.delegations[i].revoked_at = now_rfc3339();
        return match signoff::save_delegations(&root, &ds) {
            Ok(p) => {
                let _ = writeln!(io.stdout, "記録しました：{p}（この記録をコミットしてください）");
                EXIT_OK
            }
            Err(e) => {
                let _ = writeln!(io.stderr, "{e}");
                EXIT_USAGE
            }
        };
    }
    let story_id = fs.str("story");
    if story_id.is_empty() {
        let _ = writeln!(io.stderr, "使い方: sdh delegate --story <STORY-…> [--change] [-y]　／　sdh delegate --revoke [-y]");
        return EXIT_USAGE;
    }
    let Some(story) = s.stories.iter().find(|x| x.value.id == story_id) else {
        let _ = writeln!(io.stderr, "ストーリー {story_id} はありません（spec/stories/）");
        return EXIT_USAGE;
    };
    if let signoff::DelegationState::Active(i) = state {
        let _ = writeln!(io.stderr, "ストーリー {} の作業を、もう AI に任せています。先に終わらせるか、sdh delegate --revoke でやめてください", ds.delegations[i].story);
        return EXIT_FAIL;
    }
    let cycle = if fs.flag("change") { signoff::CYCLE_CHANGE } else { signoff::CYCLE_NEW };
    let until = if cycle == signoff::CYCLE_CHANGE { format!("ストーリー {story_id} の変更要求（change:<ID>）") } else { "実装と検証（verify）".to_string() };
    let st = &story.value;
    let _ = writeln!(io.stdout, "ストーリー {story_id}：{}として、{}。なぜなら、{}", st.who, st.want, st.so_that);
    let _ = writeln!(
        io.stdout,
        "この作業の審査・承認を、AI の合議（賛成派 2・中立 1・反対派 2 の 5 体の多数決）に任せます。任せるのは {until} を確認するまでの 1 回だけです。次の作業では、もう一度決めます"
    );
    if !yes {
        let _ = write!(io.stdout, "任せますか？ [y/N] ");
        let _ = io.stdout.flush();
        if !read_answer(io) {
            let _ = writeln!(io.stdout, "任せませんでした（審査・承認は、人が都度行います）");
            return EXIT_FAIL;
        }
    }
    ds.delegations.push(signoff::Delegation { story: story_id, cycle: cycle.into(), by: who, at: now_rfc3339(), revoked_at: String::new() });
    match signoff::save_delegations(&root, &ds) {
        Ok(p) => {
            let _ = writeln!(io.stdout, "記録しました：{p}（この記録をコミットしてください）");
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            EXIT_USAGE
        }
    }
}

/// sdh panel --from <票のファイル> <工程成果物>：AI の合議の票を検査し、過半数が賛成なら、審査・承認の記録を書く。
/// 人が sdh delegate で任せている間だけ使える。AI のセッションから実行してよい（票の形と、記録の前提は sdh が確かめる）。
pub fn cmd_panel(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("panel");
    fs.string("root", ".", "リポジトリの根")
        .string("from", "", "合議の票を書いた YAML のファイル（votes: 5 票、items: 残す要判断事項の理由）")
        .string("today", "", TODAY_USAGE);
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let Ok(today) = today_of(&fs, io.stderr) else { return EXIT_USAGE };
    if fs.args().len() != 1 || fs.str("from").is_empty() {
        let _ = writeln!(io.stderr, "使い方: sdh panel --from <票のファイル> <工程成果物>（field・strategy・model・feature・verify・change:<ID>）");
        return EXIT_USAGE;
    }
    let bundle = fs.args()[0].clone();
    let st = match signoff::parse(&bundle) {
        Ok((st, _)) => st,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let Some(d) = signoff::active_delegation(&s) else {
        let _ = writeln!(
            io.stderr,
            "AI に任されていません（sdh delegate の記録が無いか、使い終わったか、やめられています）。審査・承認は人に頼んでください（sdh status）"
        );
        return EXIT_FAIL;
    };
    let cur = signoff::evaluate(&s, &bundle, VERSION);
    if cur.status == signoff::VALID {
        let _ = writeln!(io.stderr, "工程成果物 {bundle} の{}は有効です。確認し直すことはありません（sdh status）", signoff::kind_text(&cur.kind));
        return EXIT_FAIL;
    }
    let prev = signoff::previous_bundle(&bundle);
    if !prev.is_empty() && signoff::evaluate(&s, &prev, VERSION).status != signoff::VALID {
        let _ = writeln!(io.stderr, "前の工程 {prev} の確認が有効ではありません。先に {prev} を確認してください（sdh panel --from <票> {prev}）");
        return EXIT_FAIL;
    }
    let round = signoff::next_panel_round(&root, &bundle);
    if round > signoff::PANEL_MAX_ROUNDS {
        let _ = writeln!(
            io.stdout,
            "{bundle} は、AI の合議で {} 回続けて通りませんでした。直し続けずに、人に確認してもらいます（sdh {} {bundle}）。合議の記録：{}",
            signoff::PANEL_MAX_ROUNDS,
            cmd_name(st.kind),
            signoff::panel_path(&bundle)
        );
        return EXIT_FAIL;
    }
    if !signoff::required_reviewers(st.name).is_empty() {
        let ps = signoff::review_problems(&s, &bundle);
        if !ps.is_empty() {
            let _ = writeln!(io.stdout, "{bundle} を AI の合議にかけるには、AI レビューの記録が要ります");
            for p in &ps {
                let _ = writeln!(io.stdout, "  - {p}");
            }
            return EXIT_FAIL;
        }
    }
    if st.name == "verify" {
        let acs: Vec<String> = s.features.iter().flat_map(|f| f.value.acceptance.iter().map(|a| a.id.clone())).collect();
        let msg = receipt_problem(&root, &acs, "");
        if !msg.is_empty() {
            let _ = writeln!(io.stdout, "{msg}");
            return EXIT_FAIL;
        }
    }
    let r = match check::run_on(&root, VERSION, today.as_deref()) {
        Ok(r) => r,
        Err(e) => return report_err(io.stderr, &e),
    };
    if st.name == "change"
        && let Err(msg) = change_receipt(&root, &s, &bundle, &r)
    {
        let _ = writeln!(io.stdout, "{msg}");
        return EXIT_FAIL;
    }
    let files = signoff::files(&s, &bundle).unwrap_or_default();
    let inside: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let blocking: Vec<&Finding> = r.findings.iter().filter(|f| (st.name == "verify" || touches(f, &inside)) && f.severity == report::SEVERITY_ERROR).collect();
    if !blocking.is_empty() {
        let _ = writeln!(io.stdout, "{bundle} に関わるエラーが {} 件あります。直してから合議にかけてください", blocking.len());
        for f in &blocking {
            let _ = writeln!(io.stdout, "  [エラー] {} {} {}", f.law, first(&f.trace), f.message);
        }
        return EXIT_FAIL;
    }
    let from = fs.str("from");
    let input: signoff::PanelInput = match std::fs::read_to_string(&from).map_err(|e| e.to_string()).and_then(|x| crate::yaml::from_str(&x).map_err(|e| e.to_string())) {
        Ok(x) => x,
        Err(e) => {
            let _ = writeln!(io.stderr, "{from} を読めません: {e}");
            return EXIT_USAGE;
        }
    };
    let approvals = match signoff::validate_votes(&input.votes) {
        Ok(n) => n,
        Err(e) => {
            let _ = writeln!(io.stderr, "{from}：{e}");
            return EXIT_USAGE;
        }
    };
    let passed = signoff::majority(approvals);
    let at = now_rfc3339();
    // 残っている要判断事項（前にそのままでよいと決めたもの以外）は、合議が理由を付けて認める。理由の無い項目があれば記録しない
    let mut resolutions = vec![];
    if passed && let Ok(v) = show::build(&s, &bundle) {
        let past = signoff::load_resolutions(&root, &bundle).unwrap_or_default();
        let mut missing = vec![];
        for q in &v.questions {
            let key = signoff::resolution_key(q.rule, &q.target);
            if past.of(&key).last().is_some_and(|p| p.how == signoff::HOW_ACCEPTED) {
                continue;
            }
            match input.items.iter().find(|i| i.key == key && !i.reason.trim().is_empty()) {
                Some(i) => resolutions.push(signoff::Resolution {
                    key: key.clone(),
                    rule: q.rule.into(),
                    title: q.title.clone(),
                    how: signoff::HOW_ACCEPTED.into(),
                    note: i.reason.trim().to_string(),
                    by: signoff::PANEL_BY.into(),
                    at: at.clone(),
                    via: "panel".into(),
                }),
                None => missing.push(format!("{key}（{}）", q.title)),
            }
        }
        if !missing.is_empty() {
            let _ = writeln!(io.stdout, "残っている要判断事項のうち、そのままでよいとする理由が items に無いものがあります（直すか、合議の理由を書く。鍵は sdh resolve {bundle} で見られる）：");
            for m in &missing {
                let _ = writeln!(io.stdout, "  - {m}");
            }
            return EXIT_FAIL;
        }
    }
    let mut snap = match signoff::snapshot(&s, &bundle) {
        Ok(x) => x,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    snap.sort_by(|a, b| a.path.cmp(&b.path));
    let panel = signoff::Panel {
        format: signoff::PANEL_FORMAT.into(),
        bundle: bundle.clone(),
        story: d.story.clone(),
        delegation: d.at.clone(),
        round,
        result: if passed { signoff::RESULT_APPROVED } else { signoff::RESULT_REJECTED }.into(),
        at: at.clone(),
        tool_version: VERSION.into(),
        files: snap.clone(),
        votes: input.votes.clone(),
    };
    let mut saved = vec![];
    match signoff::save_panel(&root, &panel) {
        Ok(p) => saved.push(p),
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    }
    if !passed {
        let _ = writeln!(io.stdout, "{bundle} は、AI の合議で通りませんでした（賛成 {approvals} 票・反対 {} 票。{round} 回目）", input.votes.len() - approvals);
        for v in input.votes.iter().filter(|v| v.vote == signoff::VOTE_REJECT) {
            let _ = writeln!(io.stdout, "  [反対] {}（{}）：{}", v.panelist, v.stance, v.reason);
            for c in &v.concerns {
                let _ = writeln!(io.stdout, "    - {c}");
            }
        }
        let _ = writeln!(io.stdout, "反対の理由を直してから、もう一度合議にかけてください（{} 回まで）。記録：{}", signoff::PANEL_MAX_ROUNDS, saved.join("・"));
        return EXIT_FAIL;
    }
    let (rround, epoch) = signoff::next_round(&s, &bundle);
    let rec = Record {
        format: signoff::FORMAT.into(),
        kind: st.kind.into(),
        bundle: bundle.clone(),
        by: signoff::PANEL_BY.into(),
        at,
        tool_version: VERSION.into(),
        files: snap,
        round: rround,
        epoch,
        via: String::new(),
    };
    match signoff::save(&root, &rec) {
        Ok(p) => saved.push(p),
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    }
    if !resolutions.is_empty() {
        match signoff::add_resolutions(&s, &bundle, resolutions) {
            Ok(p) => saved.push(p),
            Err(e) => {
                let _ = writeln!(io.stderr, "{e}");
                return EXIT_USAGE;
            }
        }
    }
    let _ = writeln!(
        io.stdout,
        "{bundle} は、AI の合議で通りました（賛成 {approvals} 票・反対 {} 票）。{}として記録しました：{}（この記録をコミットしてください）",
        input.votes.len() - approvals,
        signoff::kind_text(st.kind),
        saved.join("・")
    );
    EXIT_OK
}

//! コマンドのテスト（Go 版の signoff_test.go から移したもの）。
//! 環境変数を変えるテストがあるので、どのテストも ENV_LOCK を取ってから動く（並列のスレッドで環境変数を読み書きしないため）。

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use sdh::check::TempDir;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// 環境変数を一時的に変え、落とすときに元に戻す（Go の t.Setenv）。ENV_LOCK を取ったまま使う。
struct EnvGuard(Vec<(String, Option<std::ffi::OsString>)>);

impl EnvGuard {
    fn set(vars: &[(&str, &str)]) -> EnvGuard {
        let mut old = vec![];
        for (k, v) in vars {
            old.push((k.to_string(), std::env::var_os(k)));
            // SAFETY: どのテストも ENV_LOCK を取ってから動くので、ほかのスレッドが同時に環境変数を読み書きしない。
            unsafe { std::env::set_var(k, v) };
        }
        EnvGuard(old)
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (k, v) in self.0.drain(..) {
            // SAFETY: 同上。
            unsafe {
                match v {
                    Some(v) => std::env::set_var(&k, v),
                    None => std::env::remove_var(&k),
                }
            }
        }
    }
}

fn has(bin: &str) -> bool {
    Command::new(bin).arg("--version").output().is_ok()
}

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(root).args(args).output().unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    if !out.status.success() {
        panic!("git {args:?}: {}\n{}{}", out.status, String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
}

fn run_with(args: &[&str], answer: &str, check_human: &dyn Fn() -> Result<(), String>) -> (i32, String) {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let mut stdin = Cursor::new(answer.as_bytes().to_vec());
    let mut out: Vec<u8> = vec![];
    let mut errb: Vec<u8> = vec![];
    let code = sdh::cli::run(&args, &mut sdh::cli::Io { stdout: &mut out, stderr: &mut errb, stdin: &mut stdin, check_human });
    (code, String::from_utf8_lossy(&out).into_owned() + &String::from_utf8_lossy(&errb))
}

fn sdh(answer: &str, args: &[&str]) -> (i32, String) {
    run_with(args, answer, &|| Ok(()))
}

fn tempdir() -> TempDir {
    TempDir::new("sdh-test-").expect("一時フォルダーを作れません")
}

fn w(root: &Path, p: &str, s: &str) {
    let p = root.join(p);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, s).unwrap();
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// .sdh/attest/*.json
fn receipts(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root.join(".sdh/attest"))
        .map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn git_init(root: &Path, name: &str, email: &str) {
    git(root, &["init", "-q"]);
    git(root, &["config", "user.email", email]);
    git(root, &["config", "user.name", name]);
}

// 審査・承認の一連の流れ：書いた本人は審査できるが承認できない、別の人は承認できる、内容が変わると失効し、後の工程も失効する。

/// 審査・承認の確認に y と答え、残った要判断事項の理由（必須）を書く入力。項目の数より多めに用意する
fn yes_with_reasons() -> String {
    let mut s = "y\n".to_string();
    for i in 0..200 {
        s.push_str(&format!("テストの理由{i}\n"));
    }
    s
}

#[test]
fn signoff_flow() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(root, "spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Thing\n");
    git_init(root, "dev", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);

    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "field"]);
    assert_eq!(code, 0, "書いた本人の審査ができません: {out}");
    // 要チェック項目（sdh コマンドの規則が見つけた、人が決めること）は、審査・承認のときに示す
    assert!(out.contains("■ 要チェック項目"), "{out}");
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "strategy"]);
    assert_eq!(code, 0, "strategy の審査ができません: {out}");
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "field"]);
    assert!(code != 0 && out.contains("審査で確認します"), "field を承認で受け付けました: {out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "examinations"]);
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "model"]);
    assert!(code != 0 && out.contains("書いた人以外"), "書いた本人が承認できてしまいました: {out}");
    git(root, &["config", "user.email", "reviewer@example.com"]);
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "model"]);
    assert_eq!(code, 0, "別の人が承認できません: {out}");
    assert!(out.contains("■ 内容"), "承認のときに内容を示していません: {out}");
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("model") && !out.contains("失効"), "status が違います: {out}");

    // 検査範囲を直すと、検査範囲の審査が失効し、それを入力にした model の承認も失効する。
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\n");
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(
        out.contains("field                  審査：失効") && out.contains("model                  承認：失効"),
        "失効が伝わっていません: {out}"
    );
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(out.contains("SIGNOFF-STALE"), "check に失効が出ていません: {out}");
    // 答えが y でなければ記録しない
    let (code, _) = sdh("n\n", &["examine", "--root", r, "field"]);
    assert!(code != 0, "n と答えたのに記録しました");
}

// 要判断事項ごとの対処：審査・承認では、残っている項目を、理由と一緒に「そのまま認めた」として残す。
// 直したことは sdh resolve で残す。同じ項目がまた出たら、前の対処を一覧と要判断事項の一覧に添える。
#[test]
fn item_resolutions_are_kept() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\nout_of_field:\n  - { item: 外部, reason: ソースが無い }\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    git_init(root, "dev", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);
    let (code, list) = sdh("", &["resolve", "--root", r, "field"]);
    assert_eq!(code, 0, "{list}");
    assert!(list.contains("決めること 1　"), "{list}");
    let n = list.matches("決めること ").count();
    assert!(n >= 1);
    // 理由は必須：書かないまま入力が尽きたら、何も記録しない
    let (code, out) = sdh("y\n\n", &["examine", "--root", r, "field"]);
    assert!(code != 0 && out.contains("理由は省略できません") && out.contains("何も記録していません"), "{out}");
    assert!(!root.join("spec/examinations/field.yaml").exists() && !root.join("spec/resolutions/field.yaml").exists());
    // 審査：項目ごとに理由を書く（空行は聞き直される）
    let reasons: String = (0..n).map(|i| if i == 0 { "\n外部は別の担当が見る\n".to_string() } else { format!("理由{i}\n") }).collect();
    let (code, out) = sdh(&format!("y\n{reasons}"), &["examine", "--root", r, "field"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("spec/resolutions/field.yaml"), "{out}");
    let y = std::fs::read_to_string(root.join("spec/resolutions/field.yaml")).unwrap();
    assert_eq!(y.matches("how: accepted").count(), n, "{y}");
    assert!(y.contains("note: 外部は別の担当が見る") && y.contains("by: dev@example.com") && y.contains("via: examine"), "{y}");
    // 記録は仕様の置き場所として認められ、sdh check に「決まった置き場所でない」と出ない
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(!out.contains("spec/resolutions/field.yaml"), "{out}");
    // 直したことを残す（番号か鍵で指す。何をどう直したかは必須）
    let (code, _) = sdh("", &["resolve", "--root", r, "field", "1"]);
    assert!(code != 0, "--note が無いのに記録しました");
    let (code, out) = sdh("", &["resolve", "--root", r, "--note", "検査対象外の理由を書き直した", "field", "1"]);
    assert_eq!(code, 0, "{out}");
    let y = std::fs::read_to_string(root.join("spec/resolutions/field.yaml")).unwrap();
    assert!(y.contains("how: fixed") && y.contains("note: 検査対象外の理由を書き直した") && y.contains("via: resolve"), "{y}");
    // 一覧には、前の対処を新しいものまで出す
    let (_, list) = sdh("", &["resolve", "--root", r, "field"]);
    assert!(list.contains("前の対処：そのまま認めた") && list.contains("前の対処：直した") && list.contains("検査対象外の理由を書き直した"), "{list}");
    let (code, _) = sdh("", &["resolve", "--root", r, "--note", "x", "field", "99"]);
    assert!(code != 0, "無い番号を受け付けました");
    // 直して一覧から消えた要判断事項も、鍵で残せる
    let (code, out) = sdh("", &["resolve", "--root", r, "--note", "読み方を直した", "field", "F4:field-reader-go"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("直して消えた項目として残しました"), "{out}");
    let (code, _) = sdh("", &["resolve", "--root", r, "--note", "x", "field", "でたらめ"]);
    assert!(code != 0, "鍵の形でないものを受け付けました");
    // 仕様を直して審査が失効しても、前にそのまま認めた項目は聞き直さない。
    // 最後の対処が「直した」の項目（決めること 1）だけ、また聞く
    w(root, "spec/field.yaml", "format: sdh/field@1\n# 注釈\ncontexts: [a]\nlaws: [builtin/*]\nout_of_field:\n  - { item: 外部, reason: ソースが無い }\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "注釈"]);
    let (code, out) = sdh("y\n直してもまた出るので認める\n", &["examine", "--root", r, "field"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(out.matches("    理由：").count(), 1, "{out}");
    if n > 1 {
        assert!(out.contains(&format!("{} 件は、前にそのままでよいと決めたので、聞き直しません", n - 1)) && out.contains("理由1"), "{out}");
    }
    let y = std::fs::read_to_string(root.join("spec/resolutions/field.yaml")).unwrap();
    assert_eq!(y.matches("how: accepted").count(), n + 1, "引き継いだ項目を記録し直しました\n{y}");
    assert!(y.contains("note: 直してもまた出るので認める"), "{y}");
    // 前に認めた項目しか残っていなければ、理由を 1 つも聞かずに記録する
    w(root, "spec/field.yaml", "format: sdh/field@1\n# 注釈 2\ncontexts: [a]\nlaws: [builtin/*]\nout_of_field:\n  - { item: 外部, reason: ソースが無い }\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "注釈 2"]);
    let (code, out) = sdh("y\n", &["examine", "--root", r, "field"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("    理由：") && out.contains("記録しました"), "{out}");
}

// -y：最後の確認を聞かずに進む。残った要判断事項の理由は -y でも聞く。工程成果物の後ろに書いても効く
#[test]
fn examine_yes_skips_the_prompts() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\nout_of_field:\n  - { item: 外部, reason: ソースが無い }\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    git_init(root, "dev", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);
    // -y でも、理由が無ければ記録しない
    let (code, out) = sdh("", &["examine", "--root", r, "field", "-y"]);
    assert!(code != 0 && out.contains("審査します（-y）") && out.contains("何も記録していません"), "{out}");
    assert!(!root.join("spec/examinations/field.yaml").exists(), "{out}");
    // y を打たず、理由だけで記録する
    let reasons: String = (0..20).map(|i| format!("理由{i}\n")).collect();
    let (code, out) = sdh(&reasons, &["examine", "--root", r, "field", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("記録しました") && root.join("spec/examinations/field.yaml").exists(), "{out}");
    let y = std::fs::read_to_string(root.join("spec/resolutions/field.yaml")).unwrap();
    assert!(y.contains("how: accepted") && y.contains("note: 理由0") && y.contains("via: examine"), "{y}");
    // 審査が有効な間は、もう一度審査できない（何も聞かずにやめ、記録を変えない）
    let before = std::fs::read_to_string(root.join("spec/examinations/field.yaml")).unwrap();
    let (code, out) = sdh(&reasons, &["examine", "--root", r, "field", "-y"]);
    assert!(code != 0 && out.contains("工程成果物 field の審査は有効です") && out.contains("確認し直すことはありません") && !out.contains("理由："), "{out}");
    assert_eq!(std::fs::read_to_string(root.join("spec/examinations/field.yaml")).unwrap(), before);
    // 中身を直して失効すれば、また審査できる。-y が無く、入力も無ければ、これまでどおり記録しない
    w(root, "spec/field.yaml", "format: sdh/field@1\n# 注釈\ncontexts: [a]\nlaws: [builtin/*]\nout_of_field:\n  - { item: 外部, reason: ソースが無い }\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "注釈"]);
    let (code, out) = sdh("", &["examine", "--root", r, "field"]);
    assert!(code != 0 && out.contains("やめました"), "{out}");
}

// 取り消し（sdh undo）：いちばん新しい審査・承認から順に、git の履歴にある前の記録に戻す。前が無ければ記録を消す。
// その確かめで残した「そのまま認めた」対処も消す。取り消せるのは記録した本人だけ。AI のセッションからは実行できない
#[test]
fn undo_signoffs_newest_first() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    let read = |p: &str| std::fs::read_to_string(root.join(p)).ok();
    let commit = |m: &str| {
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "-m", m]);
    };
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\nout_of_field:\n  - { item: 外部, reason: ソースが無い }\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    git_init(root, "dev", "dev@example.com");
    commit("spec");
    let (code, out) = sdh("", &["undo", "--root", r, "-y"]);
    assert!(code != 0 && out.contains("取り消す審査・承認の記録がありません"), "{out}");
    let reasons: String = (0..20).map(|i| format!("理由{i}\n")).collect();
    // 1 回目の審査（コミットする）
    assert_eq!(sdh(&reasons, &["examine", "--root", r, "field", "-y"]).0, 0);
    let first = read("spec/examinations/field.yaml").unwrap();
    assert!(read("spec/resolutions/field.yaml").is_some());
    commit("examine 1");
    // 中身を直して 2 回目の審査。日時は秒までなので、1 秒あける
    std::thread::sleep(std::time::Duration::from_millis(1100));
    w(root, "spec/field.yaml", "format: sdh/field@1\n# 注釈\ncontexts: [a]\nlaws: [builtin/*]\nout_of_field:\n  - { item: 外部, reason: ソースが無い }\n");
    commit("注釈");
    assert_eq!(sdh(&reasons, &["examine", "--root", r, "field", "-y"]).0, 0);
    assert!(read("spec/examinations/field.yaml").unwrap().contains("round: 2\n"));
    commit("examine 2");
    // ほかの人の記録は取り消せない
    git(root, &["config", "user.email", "rev@example.com"]);
    let (code, out) = sdh("", &["undo", "--root", r, "-y"]);
    assert!(code != 0 && out.contains("あなた（rev@example.com）の記録ではない"), "{out}");
    git(root, &["config", "user.email", "dev@example.com"]);
    // n と答えれば、何も変えない
    let (code, out) = sdh("n\n", &["undo", "--root", r]);
    assert!(code != 0 && out.contains("やめました") && read("spec/examinations/field.yaml").unwrap().contains("round: 2\n"), "{out}");
    // 1 つ目の取り消し：2 回目の審査を取り消し、1 回目の記録（バイト列そのまま）に戻す。中身を直した後なので失効する
    let (code, out) = sdh("y\n", &["undo", "--root", r]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("field の審査を取り消し、前の記録（") && out.contains("取り消しました"), "{out}");
    assert_eq!(read("spec/examinations/field.yaml").unwrap(), first);
    let (_, st) = sdh("", &["status", "--root", r]);
    assert!(st.contains("失効"), "{st}");
    // 前の記録に戻したもの（新しい確かめではない）は、CI の検査に掛けない
    commit("undo");
    let (code, out) = sdh("", &["ci", "signoffs", "--root", r]);
    assert_eq!(code, 0, "取り消しで戻した記録で CI が落ちます: {out}");
    // 2 つ目の取り消し：1 回目の審査を取り消す。前の記録が無いので消し、そのとき残した対処も消す
    let (code, out) = sdh("", &["undo", "--root", r, "-y"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("前の記録が無いので、記録を削除する") && out.contains("「そのまま認めた」"), "{out}");
    assert!(read("spec/examinations/field.yaml").is_none() && read("spec/resolutions/field.yaml").is_none());
    let (code, out) = sdh("", &["undo", "--root", r, "-y"]);
    assert!(code != 0 && out.contains("取り消す審査・承認の記録がありません"), "{out}");
    // AI のセッションからは取り消せない
    let (code, _) = run_with(&["undo", "--root", r, "-y"], "", &|| Err("denied".into()));
    assert!(code != 0, "人の端末でないのに取り消せました");
}

#[test]
fn signoff_refuses_ai() {
    let _l = lock();
    let (code, _) = run_with(&["examine", "field"], "", &|| Err("denied".into()));
    assert!(code != 0, "人の端末でないのに審査できました");
}

// 基点との比較：稼働中の仕様を変更要求なしに変えるとエラー、変更要求の affects に書けば解消。--new-only は新たな指摘だけ。
#[test]
fn check_base() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b]\nlaws: [SPEC-*]\n");
    w(
        root,
        "spec/strategic/context-map.yaml",
        "format: sdh/context-map@1
contexts:
  - { name: a, status: live }
  - { name: b, status: live }
relations:
  - { id: REL-0001, upstream: a, downstream: b, pattern: customer-supplier }
",
    );
    w(root, "spec/observations/OBS-0001.yaml", "format: sdh/observation@1\nid: OBS-0001\ntitle: 問い合わせ\nsource: 問い合わせ 2026-11-01\n");
    git_init(root, "dev", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);

    w(
        root,
        "spec/strategic/context-map.yaml",
        "format: sdh/context-map@1
contexts:
  - { name: a, status: live }
  - { name: b, status: live }
relations:
  - { id: REL-0001, upstream: a, downstream: b, pattern: conformist }
",
    );
    let (code, out) = sdh("", &["check", "--root", r, "--new-only"]);
    assert!(code != 0 && out.contains("SPEC-LIVE-CHANGE") && out.contains("新規 1 件"), "稼働中の仕様の変更が出ていません: {out}");
    w(
        root,
        "spec/changes/CHG-0001.yaml",
        "format: sdh/change@1\nid: CHG-0001\ntitle: 関係の型を変える\nsources: [OBS-0001]\nkind: modify\naffects: [REL-0001]\nrationale: 上流の仕様に合わせるため\n",
    );
    let (code, out) = sdh("", &["check", "--root", r, "--base", "HEAD"]);
    assert!(code == 0 && !out.contains("SPEC-LIVE-CHANGE"), "変更要求があるのにエラーです: {out}");
}

// ひな型は、作った直後に sdh check が通る（エラーが無い）。
#[test]
fn init_and_new_pass_check() {
    let _l = lock();
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    let (code, out) = sdh("", &["init", "--root", r]);
    assert_eq!(code, 0, "{out}");
    let kinds: &[&[&str]] = &[&["feature"], &["flow"], &["observation"], &["adr"], &["change", "--affects", "main", "--source", "OBS-0001"], &["feature"]];
    for k in kinds {
        let mut args = vec!["new"];
        args.extend_from_slice(k);
        args.extend_from_slice(&["--root", r]);
        let (code, out) = sdh("", &args);
        assert_eq!(code, 0, "new {k:?}: {out}");
    }
    assert!(root.join("spec/features/FEAT-0002.yaml").exists(), "2 つ目の機能仕様が次の ID になっていません");
    let (code, out) = sdh("", &["check", "--root", r]);
    assert_eq!(code, 0, "ひな型で check がエラーになります: {out}");
}

// 影響範囲は、変えると影響が及ぶ向きにだけたどる（機能仕様から、それが触れる別の要素へは戻らない）。
#[test]
fn impact_direction() {
    let _l = lock();
    let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance/testdata/cases/01-example-valid/input");
    let (_, out) = sdh("", &["impact", "--root", s(&input), "TR-0002"]);
    let mut errs = vec![];
    // この例にはテストが無いので、影響ありの受入基準は「結び付いたテストがありません」と出る
    for want in ["FLOW-0001", "E2E-0001", "FEAT-0012", "AC-0012-01", "コンテキスト settlement", "外部の決済代行", "AC-0012-01  （結び付いたテストがありません）"] {
        if !out.contains(want) {
            errs.push(format!("{want} がありません:\n{out}"));
        }
    }
    for not in ["ordering.Order", "REL-0001", "POL-0001"] {
        if out.contains(not) {
            errs.push(format!("{not} まで広がっています:\n{out}"));
        }
    }
    assert!(errs.is_empty(), "{}", errs.join("\n"));
}

// 根拠（basis）の参照先から、影響範囲を引く。ID と根拠の両方、またはどちらも無い呼び方は断る。
#[test]
fn impact_by_basis() {
    let _l = lock();
    let dir = tempdir();
    let root = dir.path();
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [ordering]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: ordering }\n");
    w(
        root,
        "spec/contexts/ordering/model.yaml",
        "format: sdh/model@1\ncontext: ordering\naggregates:\n  - name: Order\n    invariants:\n      - id: INV-0001\n        statement: 確定した注文の明細は変えられない\n        rationale: 決済の承認額と食い違わないようにするため\n",
    );
    w(
        root,
        "spec/features/FEAT-0012.yaml",
        "format: sdh/feature@1\nid: FEAT-0012\ntitle: クーポンによる割引\nrequirements:\n  - id: REQ-0012-01\n    ears: 利用者が有効なクーポンを適用したとき、システムは税の計算の前に割引を合成しなければならない\n    rationale: 税額を割引後の額で計算する法令上の要請\n    basis:\n      - { kind: law, ref: 消費税法 第 28 条 }\n    touches: { context: ordering, elements: [Order] }\nacceptance:\n  - { id: AC-0012-01, requirement: REQ-0012-01, given: g, when: w, then: t }\n",
    );
    let r = s(root);

    let (code, out) = sdh("", &["impact", "--root", r, "--basis", "消費税法"]);
    assert_eq!(code, 0, "{out}");
    for want in ["起点：REQ-0012-01", "一致した根拠：", "REQ-0012-01（law：消費税法 第 28 条）", "AC-0012-01", "コンテキスト ordering"] {
        assert!(out.contains(want), "{want} がありません:\n{out}");
    }
    assert!(!out.contains("INV-0001"), "根拠を書いていない要素まで広がっています:\n{out}");

    let (code, out) = sdh("", &["impact", "--root", r, "--format", "json", "--basis", "消費税法"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("\"basis\": [\n    \"REQ-0012-01（law：消費税法 第 28 条）\"\n  ]"), "JSON に一致した根拠がありません:\n{out}");

    // ID から引いたときは、一致した根拠の節を出さない。
    let (code, out) = sdh("", &["impact", "--root", r, "INV-0001"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("一致した根拠"), "{out}");

    // 断る呼び方：一致する根拠が無い、ID と根拠の両方を渡す、どちらも渡さない。
    let (code, out) = sdh("", &["impact", "--root", r, "--basis", "個人情報保護法"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("根拠 個人情報保護法 を参照先に含む要素が、仕様にありません（仕様に書かれている参照先：消費税法 第 28 条）"), "{out}");
    let (code, out) = sdh("", &["impact", "--root", r, "--basis", "消費税法", "INV-0001"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("sdh impact --basis <根拠の参照先>"), "{out}");
    let (code, out) = sdh("", &["impact", "--root", r]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("使い方: sdh impact <CHG または ID>"), "{out}");
}

// 根拠（basis）の形：種類は閉じた語彙、種類と参照先は必須。書かない仕様は、今までどおり通る。
#[test]
fn basis_schema() {
    let _l = lock();
    let dir = tempdir();
    let root = dir.path();
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [ordering]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: ordering }\n");
    let model = |basis: &str| format!("format: sdh/model@1\ncontext: ordering\naggregates:\n  - name: Order\n    invariants:\n      - id: INV-0001\n        statement: s\n        rationale: r\n{basis}");
    let r = s(root);

    for ok in ["", "        basis: []\n", "        basis:\n          - { kind: internal-rule, ref: 経理規程 3.2 }\n          - { kind: standard, ref: JIS X 0401 }\n"] {
        w(root, "spec/contexts/ordering/model.yaml", &model(ok));
        let (code, out) = sdh("", &["check", "--root", r]);
        assert_eq!(code, 0, "通るはずの根拠 {ok:?} で check が落ちます:\n{out}");
    }
    for (bad, want) in [
        ("        basis:\n          - { kind: rumor, ref: x }\n", "basis の kind \"rumor\" は使えません（使えるのは law・contract・standard・internal-rule・decision）"),
        ("        basis:\n          - { kind: law }\n", "aggregates[0].invariants[0].basis[0]：必須の項目 \"ref\" がありません"),
        ("        basis:\n          - { ref: 消費税法 }\n", "aggregates[0].invariants[0].basis[0]：必須の項目 \"kind\" がありません"),
        ("        basis:\n          - { kind: law, ref: 消費税法, article: 28 }\n", "aggregates[0].invariants[0].basis[0]：不明な項目 \"article\" があります"),
        ("        basis: { kind: law, ref: 消費税法 }\n", "値の型が違います"),
    ] {
        w(root, "spec/contexts/ordering/model.yaml", &model(bad));
        let (code, out) = sdh("", &["check", "--root", r]);
        assert_ne!(code, 0, "落ちるはずの根拠 {bad:?} で check が通ります:\n{out}");
        assert!(out.contains("SPEC-SCHEMA") && out.contains(want), "{want} がありません:\n{out}");
    }
}

// 影響範囲は、変える要素に関わる目標（品質の目標・運用の項目）まで届く。
#[test]
fn impact_reaches_monitoring() {
    let _l = lock();
    let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance/testdata/cases/18-threshold/input");
    let (code, out) = sdh("", &["impact", "--root", s(&input), "CHG-0001"]);
    assert!(code == 0 && out.contains("影響あり（監視）") && out.contains("OPS-0001（運用の項目）") && out.contains("QLT-0002（品質の目標）"), "監視まで届いていません:\n{out}");
    assert!(!out.contains("OPS-0002"), "関わらない目標まで広がっています:\n{out}");
    let (_, out) = sdh("", &["impact", "--root", s(&input), "--format", "json", "TR-0001"]);
    assert!(out.contains("\"monitoring\"") && out.contains("OPS-0002（運用の項目）"), "下流のコンテキストを見張る目標に届いていません:\n{out}");
}

fn threshold_spec(root: &Path) {
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*, THRESHOLD-CHANGE]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(
        root,
        "spec/strategic/quality.yaml",
        "format: sdh/quality@1\ngoals:\n  - { id: QLT-0001, statement: 応答は 2 秒以内, measured_by: 日次の集計, unit: 秒, threshold: { max: 2 }, relates_to: [a] }\n",
    );
}

// しきい値を外れた観測記録に変更要求が無ければ警告する。変更要求の出典に挙げると消える。範囲の中なら出ない。
#[test]
fn threshold_change() {
    let _l = lock();
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    threshold_spec(root);
    let obs = |v: &str| format!("format: sdh/observation@1\nid: OBS-0001\ntitle: 遅い\nsource: 計測 2026-11-30\nmeasurements:\n  - {{ target: QLT-0001, value: {v} }}\n");

    w(root, "spec/observations/OBS-0001.yaml", &obs("2"));
    let (code, out) = sdh("", &["check", "--root", r]);
    assert!(code == 0 && !out.contains("THRESHOLD-CHANGE"), "しきい値ちょうどで警告が出ています: {out}");

    w(root, "spec/observations/OBS-0001.yaml", &obs("2.8"));
    let (code, out) = sdh("", &["check", "--root", r]);
    assert!(code == 0 && out.contains("[警告] THRESHOLD-CHANGE spec/observations/OBS-0001.yaml:2") && out.contains("測った値 2.8 秒が、QLT-0001 のしきい値（2 秒以下）を外れています"), "警告が出ていません: {out}");

    w(root, "spec/changes/CHG-0001.yaml", "format: sdh/change@1\nid: CHG-0001\ntitle: 速くする\nsources: [OBS-0001]\nkind: modify\naffects: [a]\nrationale: 応答が目標を超えたため\n");
    let (code, out) = sdh("", &["check", "--root", r]);
    assert!(code == 0 && !out.contains("THRESHOLD-CHANGE"), "変更要求があるのに警告が出ています: {out}");

    // 検査範囲の laws に入れなければ、この法則は走らない
    std::fs::remove_file(root.join("spec/changes/CHG-0001.yaml")).unwrap();
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\n");
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(!out.contains("THRESHOLD-CHANGE"), "検査範囲に無い法則が走っています: {out}");
}

// 目標と測った値の形の誤りは、エラーにする。
#[test]
fn threshold_schema_errors() {
    let _l = lock();
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    threshold_spec(root);
    w(
        root,
        "spec/strategic/quality.yaml",
        "format: sdh/quality@1\ngoals:\n  - { id: OPS-0001, statement: s, threshold: { min: 5, max: 1 } }\n  - { id: QLT-0002, statement: s, threshold: {}, relates_to: [NOPE-0001] }\n  - { id: QLT-0003, measured_by: m }\n",
    );
    w(root, "spec/operations.yaml", "format: sdh/operations@1\nitems:\n  - { id: OPS-0002, statement: s, limit: 3 }\n");
    w(root, "spec/observations/OBS-0001.yaml", "format: sdh/observation@1\nid: OBS-0001\ntitle: t\nsource: 計測 2026-11-30\nmeasurements:\n  - { target: QLT-0099, value: 1 }\n  - { target: QLT-0002 }\n");
    let (code, out) = sdh("", &["check", "--root", r]);
    assert!(code != 0, "形の誤りがエラーになっていません: {out}");
    for want in [
        "ID \"OPS-0001\" の種類が違います（ここでは QLT-）",
        "min（5）が max（1）より大きくなっています",
        "QLT-0002 のしきい値（threshold）に min も max もありません",
        "要素 \"NOPE-0001\" は仕様にありません",
        "goals[2]：必須の項目 \"statement\" がありません",
        "items[0]：不明な項目 \"limit\" があります",
        "目標 \"QLT-0099\" は quality.yaml・operations.yaml にありません",
        "measurements[1]：必須の項目 \"value\" がありません",
    ] {
        assert!(out.contains(want), "{want} がありません:\n{out}");
    }
}

// 形を決める前に書かれた（format の無い）quality.yaml・operations.yaml は、エラーにせず、未観測として出す。
#[test]
fn unformed_quality_stays_readable() {
    let _l = lock();
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    threshold_spec(root);
    w(root, "spec/strategic/quality.yaml", "goals:\n  - name: 応答時間\n    measured_by: 日次の集計\n");
    w(root, "spec/operations.yaml", "backup: 毎日\n");
    let (code, out) = sdh("", &["check", "--root", r, "--format", "json"]);
    assert!(code == 0 && !out.contains("\"severity\": \"error\""), "旧い形のファイルがエラーになっています: {out}");
    for f in ["spec/strategic/quality.yaml", "spec/operations.yaml"] {
        assert!(out.contains(&format!("\"what\": \"{f}\"")), "{f} が未観測に出ていません: {out}");
    }
    assert!(out.contains("format が無いので、形を検査していない"), "{out}");
}

// 変更要求の承認：影響範囲に入る受入基準が、今のコミットの受領証ですべて通っていないと承認できない。
// 影響範囲に入らない受入基準（別の機能仕様）は見ない。影響範囲に受入基準が無い変更要求は、受領証が無くても承認できる。
#[test]
fn change_approval_needs_receipt() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    if !has("sh") {
        eprintln!("sh がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a, b, c]\nlaws: [SPEC-*]\ncode:\n  include: [test/**]\n  readers:\n    - { lang: go, by: telescope }\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n  - { name: b }\n  - { name: c }\n");
    w(root, "spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Order\n");
    w(root, "spec/contexts/b/model.yaml", "format: sdh/model@1\ncontext: b\naggregates:\n  - name: Stock\n");
    w(
        root,
        "spec/features/FEAT-0001.yaml",
        "format: sdh/feature@1
id: FEAT-0001
title: t
requirements:
  - id: REQ-0001-01
    ears: x
    rationale: y
    touches: { context: a, elements: [Order] }
acceptance:
  - { id: AC-0001-01, requirement: REQ-0001-01, given: a, when: b, then: c }
  - { id: AC-0001-02, requirement: REQ-0001-01, given: a, when: b, then: c }
",
    );
    // Order に触れない機能仕様。テストが無い（not_run）が、CHG-0001 の影響範囲に入らないので、承認を止めない
    w(
        root,
        "spec/features/FEAT-0002.yaml",
        "format: sdh/feature@1\nid: FEAT-0002\ntitle: t\nrequirements:\n  - { id: REQ-0002-01, ears: x, rationale: y }\nacceptance:\n  - { id: AC-0002-01, requirement: REQ-0002-01, given: a, when: b, then: c }\n",
    );
    w(root, "spec/observations/OBS-0001.yaml", "format: sdh/observation@1\nid: OBS-0001\ntitle: 問い合わせ\nsource: 問い合わせ 2026-11-01\n");
    w(root, "spec/changes/CHG-0001.yaml", "format: sdh/change@1\nid: CHG-0001\ntitle: 注文を変える\nsources: [OBS-0001]\nkind: modify\naffects: [Order]\nrationale: r\n");
    w(root, "spec/changes/CHG-0002.yaml", "format: sdh/change@1\nid: CHG-0002\ntitle: 在庫を変える\nsources: [OBS-0001]\nkind: modify\naffects: [Stock]\nrationale: r\n");
    // 関係もモデルもコードも無いコンテキスト。影響範囲をたどれない（sdh impact は、その要素を「たどれない部分」に出す）
    w(root, "spec/changes/CHG-0003.yaml", "format: sdh/change@1\nid: CHG-0003\ntitle: c を変える\nsources: [OBS-0001]\nkind: modify\naffects: [c]\nrationale: r\n");
    w(root, "test/a/a_test.go", "package a\n\nimport \"testing\"\n\n// AC-0001-01\nfunc TestOne(t *testing.T) {}\n\nfunc TestAC_0001_02_Two(t *testing.T) {}\n");
    // テストのコマンドの代わりに、go test -json の出力を書いたファイルを出す（go が無くても動くように）
    w(root, "fail.txt", "{\"Action\":\"pass\",\"Test\":\"TestOne\"}\n{\"Action\":\"fail\",\"Test\":\"TestAC_0001_02_Two\"}\n");
    w(root, "pass.txt", "{\"Action\":\"pass\",\"Test\":\"TestOne\"}\n{\"Action\":\"pass\",\"Test\":\"TestAC_0001_02_Two\"}\n");
    git_init(root, "dev", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);
    git(root, &["config", "user.email", "reviewer@example.com"]);

    // sdh impact は、再実行するテストを受入基準ごとに出す
    let (code, out) = sdh("", &["impact", "--root", r, "CHG-0001"]);
    assert!(
        code == 0
            && out.contains("再実行するテスト")
            && out.contains("AC-0001-01  TestOne（test/a/a_test.go）")
            && out.contains("AC-0001-02  TestAC_0001_02_Two（test/a/a_test.go）")
            && !out.contains("AC-0002-01"),
        "再実行するテストの一覧が違います: {out}"
    );
    let (_, out) = sdh("", &["impact", "--root", r, "--format", "json", "CHG-0001"]);
    assert!(out.contains(r#""acceptance": ["#) && out.contains(r#""test": "TestOne""#), "JSON に再実行するテストがありません: {out}");

    // 影響範囲に受入基準が無い変更要求は、受領証が無くても承認できる。受領証で検査していないことを示す
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "change:CHG-0002"]);
    assert!(code == 0 && out.contains("受領証で検査していないこと") && out.contains("影響範囲に受入基準が無い"), "影響範囲に受入基準が無い変更要求を承認できません: {out}");
    // affects の要素から何もたどれない変更要求も、これまでどおり承認できる。受領証で検査していないことを示す
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "change:CHG-0003"]);
    assert!(code == 0 && out.contains("影響範囲をたどれない"), "影響範囲をたどれない変更要求を承認できません: {out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "approval"]);

    // 受領証が無ければ、承認できない
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "change:CHG-0001"]);
    assert!(code != 0 && out.contains("受領証が無い"), "受領証が無いのに承認できました: {out}");
    assert!(!root.join("spec/approvals/change-CHG-0001.yaml").exists(), "受領証が無いのに記録しました");

    // 影響範囲に入る受入基準が落ちていれば、承認できない
    let (_, out) = sdh("", &["attest", "--root", r, "--", "sh", "-c", "cat fail.txt"]);
    assert!(out.contains("fail 1"), "受領証が違います: {out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "receipt"]);
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "change:CHG-0001"]);
    assert!(
        code != 0 && out.contains("変更要求 CHG-0001 の影響範囲") && out.contains("AC-0001-02：fail") && !out.contains("AC-0001-01") && !out.contains("AC-0002-01"),
        "落ちた受入基準があるのに承認できたか、示し方が違います: {out}"
    );
    assert!(!root.join("spec/approvals/change-CHG-0001.yaml").exists(), "落ちた受入基準があるのに記録しました");

    // すべて通っていれば、承認できる（影響範囲に入らない AC-0002-01 は not_run のままでよい）
    let (code, out) = sdh("", &["attest", "--root", r, "--", "sh", "-c", "cat pass.txt"]);
    assert!(code == 0 && out.contains("pass 2") && out.contains("not_run 1"), "受領証が違います: {out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "receipt"]);
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "change:CHG-0001"]);
    assert_eq!(code, 0, "受領証で通っているのに承認できません: {out}");
    assert!(!out.contains("受領証で検査していないこと"), "{out}");
    assert!(root.join("spec/approvals/change-CHG-0001.yaml").exists(), "承認の記録がありません");

    // コミットしていない変更がある状態で作った受領証（dirty）は使わない
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "approval"]);
    w(root, "note.txt", "x\n");
    let (_, out) = sdh("", &["attest", "--root", r, "--", "sh", "-c", "cat pass.txt"]);
    assert!(out.contains("pass 2"), "受領証が違います: {out}");
    let m = receipts(root);
    let dirty = m.iter().filter(|p| std::fs::read_to_string(p).unwrap().contains(r#""dirty": true"#)).count();
    assert_eq!(dirty, 1, "コミットしていない変更があるのに、dirty と記録していません");
    // 承認が有効な間は承認し直せないので、承認の記録を外してから確かめる
    std::fs::remove_file(root.join("spec/approvals/change-CHG-0001.yaml")).unwrap();
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "change:CHG-0001"]);
    assert!(code != 0 && out.contains("コミットしていない変更がある状態で作られています"), "dirty の受領証で承認できました: {out}");
}

// 変更要求の原因の種類（cause）：閉じた語彙で、任意。sdh new・sdh check・sdh impact・sdh status に出る。
#[test]
fn change_cause() {
    let _l = lock();
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    let (code, out) = sdh("", &["init", "--root", r]);
    assert_eq!(code, 0, "{out}");

    // sdh new change：--cause を書けば行に入り、省けばコメントで残る。語彙に無い値は断る
    let (code, out) = sdh("", &["new", "change", "--root", r, "--affects", "main", "--source", "issue-1", "--cause", "typo"]);
    assert!(code != 0 && out.contains("--cause typo は使えません") && out.contains("environment・learning・correction"), "{out}");
    assert!(!root.join("spec/changes/CHG-0001.yaml").exists());
    let (code, out) = sdh("", &["new", "change", "--root", r, "--affects", "main", "--source", "issue-1", "--cause", "correction"]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = sdh("", &["new", "change", "--root", r, "--affects", "main", "--source", "issue-2"]);
    assert_eq!(code, 0, "{out}");
    let c1 = std::fs::read_to_string(root.join("spec/changes/CHG-0001.yaml")).unwrap();
    let c2 = std::fs::read_to_string(root.join("spec/changes/CHG-0002.yaml")).unwrap();
    assert!(c1.contains("\ncause: correction"), "{c1}");
    assert!(c2.contains("\n# cause:") && !c2.contains("\ncause:"), "{c2}");
    // 原因の種類が無い変更要求（これまでの書き方）も、そのまま check を通る
    let (code, out) = sdh("", &["check", "--root", r]);
    assert_eq!(code, 0, "{out}");

    // 見直し始める工程と、確認し直す工程成果物（main はコンテキストなので、戦略設計へ戻る）
    let (code, out) = sdh("", &["impact", "--root", r, "CHG-0001"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("見直し始める工程：2 戦略設計（strategy の成果物から見直す）"), "{out}");
    assert!(out.contains("  main：2 戦略設計"), "{out}");
    assert!(out.contains("確認し直す工程成果物：\n  strategy（審査。起点の要素があるファイルを含む）\n  model（承認。起点の要素があるファイルを含む）"), "{out}");
    let (code, out) = sdh("", &["impact", "--root", r, "--format", "json", "CHG-0001"]);
    assert!(code == 0 && out.contains("\"rework\"") && out.contains("\"bundle\": \"strategy\""), "{out}");

    // 不備の訂正の集中：correction だけを数え、原因の種類が無いものは数えていないと出す
    let (code, out) = sdh("", &["status", "--root", r]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("不備の訂正（cause: correction）の変更要求：1 件（CHG-0001）"), "{out}");
    assert!(out.contains("  工程ごと：2 戦略設計 1 件") && out.contains("  要素ごと：main 1 件"), "{out}");
    assert!(out.contains("原因の種類（cause）が無い変更要求 1 件は、数えていません"), "{out}");

    // 語彙に無い値は、形の検査のエラー
    w(root, "spec/changes/CHG-0002.yaml", &c2.replace("# cause:   ", "cause: typo"));
    let (code, out) = sdh("", &["check", "--root", r]);
    assert!(code != 0 && out.contains("SPEC-SCHEMA") && out.contains("cause \"typo\" は使えません（使えるのは environment・learning・correction）"), "{out}");

    // correction が 1 件も無ければ、sdh status に集計を出さない
    std::fs::remove_file(root.join("spec/changes/CHG-0002.yaml")).unwrap();
    w(root, "spec/changes/CHG-0001.yaml", &c1.replace("cause: correction", "cause: learning  "));
    let (code, out) = sdh("", &["status", "--root", r]);
    assert!(code == 0 && !out.contains("不備の訂正"), "{out}");
}

// CI の確かめ：承認した人が記録をコミットしていれば通る。別の人が記録を書いてコミットしたり、書いた人が承認したりすると止まる。
#[test]
fn ci_signoffs() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("GITHUB_ACTIONS", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    git_init(root, "x", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);
    sdh(&yes_with_reasons(), &["examine", "--root", r, "field"]);
    sdh(&yes_with_reasons(), &["examine", "--root", r, "strategy"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "examinations"]);
    git(root, &["config", "user.email", "rev@example.com"]);
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "model"]);
    assert_eq!(code, 0, "{out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "approval"]);
    let (code, out) = sdh("", &["ci", "signoffs", "--root", r]);
    assert_eq!(code, 0, "正しい記録で CI が落ちます: {out}");

    // 書いた人（dev）が仕様を直し、承認の記録を「rev が承認した」と書き換えてコミットする
    git(root, &["config", "user.email", "dev@example.com"]);
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a, title: A }\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "edit"]);
    let rec = std::fs::read_to_string(root.join("spec/approvals/model.yaml")).unwrap_or_default();
    let b = Command::new("git").arg("-C").arg(root).args(["hash-object", "spec/strategic/context-map.yaml"]).output().unwrap().stdout;
    let forged = rec.replacen(&blob_of(&rec, "spec/strategic/context-map.yaml"), String::from_utf8_lossy(&b).trim(), 1);
    w(root, "spec/approvals/model.yaml", &forged);
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "forged approval"]);
    let (code, out) = sdh("", &["ci", "signoffs", "--root", r]);
    assert!(code != 0 && out.contains("記録をコミットした人"), "書き換えた承認の記録を見逃しました: {out}");
}

fn blob_of(rec: &str, path: &str) -> String {
    let lines: Vec<&str> = rec.split('\n').collect();
    for (i, l) in lines.iter().enumerate() {
        if l.contains(&format!("path: {path}")) && i + 1 < lines.len() {
            let t = lines[i + 1].trim();
            return t.strip_prefix("blob:").unwrap_or(t).trim().to_string();
        }
    }
    "?".into()
}

// 受領証と再実行：受領証のとおりなら通り、受領証を偽ると止まる。
#[test]
fn attest_and_recheck() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    if !has("go") {
        eprintln!("go がありません");
        return;
    }
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "go.mod", "module example.com/t\n\ngo 1.22\n");
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\ncode:\n  include: [test/**]\n  readers:\n    - { lang: go, by: telescope }\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(
        root,
        "spec/features/FEAT-0001.yaml",
        "format: sdh/feature@1
id: FEAT-0001
title: t
requirements:
  - { id: REQ-0001-01, ears: x, rationale: y }
acceptance:
  - { id: AC-0001-01, requirement: REQ-0001-01, given: a, when: b, then: c }
  - { id: AC-0001-02, requirement: REQ-0001-01, given: a, when: b, then: c }
",
    );
    w(root, "test/a/a_test.go", "package a\n\nimport \"testing\"\n\n// AC-0001-01\nfunc TestOne(t *testing.T) {}\n\nfunc TestAC_0001_02_Two(t *testing.T) {}\n");
    git_init(root, "x", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "init"]);
    let (code, out) = sdh("", &["attest", "--root", r, "--", "go", "test", "-json", "./..."]);
    assert!(code == 0 && out.contains("pass 2"), "受領証が違います: {out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "receipt"]);
    let (code, out) = sdh("", &["recheck", "--root", r]);
    assert_eq!(code, 0, "受領証のとおりなのに recheck が落ちます: {out}");
    // 合議の記録とデモをコミットし、マージコミットで取り込んでも、受領証を引き継ぐ（#68・#70）
    git(root, &["branch", "first"]);
    git(root, &["branch", "work"]);
    git(root, &["checkout", "-q", "-b", "trunk", "HEAD~1"]); // 受領証の前から分かれた、取り込む側
    w(root, "test/a/old.go", "package a\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "trunk"]);
    git(root, &["checkout", "-q", "work"]);
    git(root, &["merge", "-q", "--no-edit", "trunk"]);
    let (code, out) = sdh("", &["recheck", "--root", r]);
    assert!(code != 0 && out.contains("受領証が無い"), "テストしていないコードが入ったマージで、受領証を引き継ぎました: {out}");
    let (code, out) = sdh("", &["attest", "--root", r, "--", "go", "test", "-json", "./..."]);
    assert_eq!(code, 0, "{out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "receipt 2"]);
    w(root, "spec/panels/verify.yaml", "x: 1\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "panel"]);
    w(root, "demo/product.yaml", "x: 1\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "demo"]);
    git(root, &["checkout", "-q", "trunk"]);
    git(root, &["merge", "-q", "--no-ff", "--no-edit", "work"]);
    w(root, "demo/product.yaml", "x: 2\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "demo 2"]);
    let (code, out) = sdh("", &["recheck", "--root", r]);
    assert_eq!(code, 0, "マージコミットで受領証が途切れました: {out}");
    git(root, &["checkout", "-q", "first"]);
    // 受領証を偽る（通ったテストを落ちたことにする）
    let m = receipts(root);
    let b = std::fs::read_to_string(&m[0]).unwrap();
    std::fs::write(&m[0], b.replacen(r#""TestOne": "pass""#, r#""TestOne": "fail""#, 1)).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "forged"]);
    let (code, out) = sdh("", &["recheck", "--root", r]);
    assert!(code != 0 && out.contains("合いません"), "偽った受領証を見逃しました: {out}");
}

// 受領証と再実行（Rust）：cargo test の出力から受入基準ごとの合否を読み、再実行で照合する。
#[test]
fn attest_and_recheck_cargo() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    if !has("cargo") {
        eprintln!("cargo がありません");
        return;
    }
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    // cargo test が作る target と Cargo.lock を、受領証のコミットに混ぜない（混ざると、受領証のコミットがテストの対象を変えたことになる）
    w(root, ".gitignore", "/target\n/Cargo.lock\n");
    w(root, "Cargo.toml", "[package]\nname = \"t\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n");
    w(root, "src/lib.rs", "#[cfg(test)]\nmod tests {\n    #[test]\n    fn ac_0001_01_x() {}\n    #[test]\n    fn ac_0001_02_y() {}\n}\n");
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\ncode:\n  include: [src/**]\n  readers:\n    - { lang: rust, by: telescope }\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(
        root,
        "spec/features/FEAT-0001.yaml",
        "format: sdh/feature@1
id: FEAT-0001
title: t
requirements:
  - { id: REQ-0001-01, ears: x, rationale: y }
acceptance:
  - { id: AC-0001-01, requirement: REQ-0001-01, given: a, when: b, then: c }
  - { id: AC-0001-02, requirement: REQ-0001-01, given: a, when: b, then: c }
",
    );
    git_init(root, "x", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "init"]);
    let (code, out) = sdh("", &["attest", "--root", r, "--", "cargo", "test"]);
    assert!(code == 0 && out.contains("pass 2"), "受領証が違います: {out}");
    let m = receipts(root);
    let b = std::fs::read_to_string(&m[0]).unwrap();
    assert!(b.contains(r#""reader": "cargo-test""#) && b.contains(r#""tests::ac_0001_01_x": "pass""#), "受領証の読んだ形・テストの名前が違います: {b}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "receipt"]);
    let (code, out) = sdh("", &["recheck", "--root", r]);
    assert_eq!(code, 0, "受領証のとおりなのに recheck が落ちます: {out}");
}

// 状態の遷移：到達できない状態・出ていく遷移の無い状態・宣言の無い状態はエラー、直せば通る。遷移を書いていない仕様は、今までどおり読める。
#[test]
fn state_transitions() {
    let _l = lock();
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    let model = |body: &str| format!("format: sdh/model@1\ncontext: a\naggregates:\n  - name: Order\n    states: [draft, confirmed, cancelled]\n{body}");
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*, STATE-*]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");

    // 遷移を書いていない（今までの書き方）：エラーにせず、未観測として出す
    w(root, "spec/contexts/a/model.yaml", &model("    commands:\n      - name: confirm\n"));
    let (code, out) = sdh("", &["check", "--root", r, "--format", "json"]);
    assert!(code == 0 && !out.contains("\"law\": \"STATE-") && out.contains("a.Order の状態の遷移"), "遷移の無い仕様の扱いが違います: {out}");

    // cancelled に着けず、confirmed に出口が無い
    w(root, "spec/contexts/a/model.yaml", &model("    commands:\n      - name: confirm\n        from: [draft]\n        to: confirmed\n"));
    let (code, out) = sdh("", &["check", "--root", r]);
    assert!(code != 0 && out.contains("STATE-UNREACHABLE") && out.contains("STATE-DEAD-END"), "到達できない状態・遷移先の無い状態を見逃しました: {out}");
    assert!(!out.contains("STATE-UNDECLARED"), "宣言のある状態を、宣言が無いと言っています: {out}");

    // states に無い状態への遷移
    w(root, "spec/contexts/a/model.yaml", &model("    terminal: [cancelled]\n    commands:\n      - name: confirm\n        from: [draft]\n        to: confirmd\n      - name: cancel\n        from: [draft, confirmed]\n        to: cancelled\n"));
    let (code, out) = sdh("", &["check", "--root", r]);
    assert!(code != 0 && out.contains("STATE-UNDECLARED") && out.contains("confirmd"), "宣言の無い状態への遷移を見逃しました: {out}");

    // from だけの遷移は、形の誤り
    w(root, "spec/contexts/a/model.yaml", &model("    commands:\n      - name: confirm\n        from: [draft]\n"));
    let (code, out) = sdh("", &["check", "--root", r]);
    assert!(code != 0 && out.contains("SPEC-SCHEMA") && out.contains("from だけ"), "片方だけの遷移を見逃しました: {out}");

    // 直すと通る
    w(root, "spec/contexts/a/model.yaml", &model("    terminal: [cancelled]\n    commands:\n      - name: confirm\n        from: [draft]\n        to: confirmed\n      - name: cancel\n        from: [draft, confirmed]\n        to: cancelled\n"));
    let (code, out) = sdh("", &["check", "--root", r, "--format", "json"]);
    assert!(code == 0 && !out.contains("STATE-") && !out.contains("状態の遷移"), "正しい遷移なのに指摘か未観測があります: {out}");
}

// 公開の契約：中身を変えて版を上げないとエラー、版を上げれば通る。
#[test]
fn contract_version() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    let model = |version: i32, fields: &str| format!("format: sdh/model@1\ncontext: a\nevents:\n  - name: Done\n    version: {version}\n    published: true\n    fields:\n{fields}");
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*, CONTRACT-VERSION]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(root, "spec/contexts/a/model.yaml", &model(1, "      - { name: id, type: string }\n"));
    git_init(root, "dev", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);

    w(root, "spec/contexts/a/model.yaml", &model(1, "      - { name: id, type: string }\n      - { name: at, type: time }\n"));
    let (code, out) = sdh("", &["check", "--root", r, "--base", "HEAD"]);
    assert!(code != 0 && out.contains("CONTRACT-VERSION"), "版の付け忘れを見逃しました: {out}");
    w(root, "spec/contexts/a/model.yaml", &model(2, "      - { name: id, type: string }\n      - { name: at, type: time }\n"));
    let (code, out) = sdh("", &["check", "--root", r, "--base", "HEAD"]);
    assert!(code == 0 && !out.contains("CONTRACT-VERSION"), "版を上げたのにエラーです: {out}");
    w(root, "spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\nevents:\n  - name: Done\n    version: 1\n    published: true\n");
    let (code, out) = sdh("", &["check", "--root", r]);
    assert!(code != 0 && out.contains("fields"), "中身の無い公開のイベントを見逃しました: {out}");
}

// 状態は審査・承認の記録から決まる：機能仕様の承認が有効になると、テストの無い受入基準を警告し、テストを 1 つも読めていない原因も示す。
// status に draft を書くと、書かないよう示す。
#[test]
fn status_derived_from_signoffs() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "go.mod", "module example.com/t\n\ngo 1.22\n");
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\ncode:\n  include: [src/**]\n  readers:\n    - { lang: go, by: telescope }\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(
        root,
        "spec/features/FEAT-0001.yaml",
        "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - { id: REQ-0001-01, ears: x, rationale: y }\nacceptance:\n  - { id: AC-0001-01, requirement: REQ-0001-01, given: a, when: b, then: c }\n",
    );
    w(root, "test/a_test.go", "package a\n\n// AC-0001-01\nfunc TestA(t *testing.T) {}\n"); // 検査範囲（src/**）の外
    git_init(root, "x", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(!out.contains("AC-TEST"), "書く途中の機能仕様で AC-TEST が出ました: {out}");
    sdh(&yes_with_reasons(), &["examine", "--root", r, "field"]);
    sdh(&yes_with_reasons(), &["examine", "--root", r, "strategy"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "examinations"]);
    git(root, &["config", "user.email", "rev@example.com"]);
    sdh(&yes_with_reasons(), &["approve", "--root", r, "model"]);
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "feature"]);
    assert_eq!(code, 0, "{out}");
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(
        out.contains("[警告] AC-TEST") && out.contains("承認済み") && out.contains("1 つも読めていません"),
        "承認済みの機能仕様のテストの抜けが出ていません: {out}"
    );
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a, status: draft }\n");
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(out.contains("status \"draft\" は書きません"), "status: draft を見逃しました: {out}");
}

// 検証できない語：要求の ears と受入基準の then にあると SPEC-BLUR の警告になる。語を無くすと消える。理由を書けば受け容れられ、文を変えると受容が外れる。
#[test]
fn vague_words_warned_and_accepted() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    let feature = |ears: &str, then: &str| {
        format!(
            "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - id: REQ-0001-01\n    ears: {ears}\n    rationale: y\n    touches: {{ context: a, elements: [Thing] }}\nacceptance:\n  - id: AC-0001-01\n    requirement: REQ-0001-01\n    given: a\n    when: b\n    then: {then}\n"
        )
    };
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(root, "spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Thing\n");
    git_init(root, "dev", "dev@example.com");

    // 語が無ければ警告は出ない
    w(root, "spec/features/FEAT-0001.yaml", &feature("注文を受けたとき、システムは 5 秒以内に受付番号を返さなければならない", "受付番号が 1 つ返る"));
    let (code, out) = sdh("", &["check", "--root", r]);
    assert!(code == 0 && !out.contains("SPEC-BLUR"), "語が無いのに警告が出ました: {out}");

    // ears と then のそれぞれに警告が出る（エラーではないので、検査は通る）
    w(root, "spec/features/FEAT-0001.yaml", &feature("注文を受けたとき、システムは速やかに受付番号を返さなければならない", "適切な受付番号が返る"));
    let (code, out) = sdh("", &["check", "--root", r]);
    assert_eq!(code, 0, "警告だけなのに検査が落ちました: {out}");
    assert!(
        out.contains("[警告] SPEC-BLUR spec/features/FEAT-0001.yaml:5  REQ-0001-01：ears に、検証できない語があります（「速やかに」）"),
        "ears の警告がありません: {out}"
    );
    assert!(
        out.contains("[警告] SPEC-BLUR spec/features/FEAT-0001.yaml:10  AC-0001-01：then に、検証できない語があります（「適切な」）"),
        "then の警告がありません: {out}"
    );

    // 理由を書いて受け容れる。受け容れるのは、その位置の警告だけ
    let (code, out) = sdh("y\n", &["accept", "--root", r, "--law", "SPEC-BLUR", "--at", "spec/features/FEAT-0001.yaml:5", "--reason", "応答の時間は、運用の合意で別に決めるため"]);
    assert_eq!(code, 0, "受け容れられません: {out}");
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(out.contains("[警告・受容済み] SPEC-BLUR spec/features/FEAT-0001.yaml:5"), "ears の警告が受容済みになっていません: {out}");
    assert!(out.contains("[警告] SPEC-BLUR spec/features/FEAT-0001.yaml:10"), "then の警告まで消えました: {out}");

    // 文を変えて語が増えると、メッセージが変わるので、受容は外れる
    w(root, "spec/features/FEAT-0001.yaml", &feature("注文を受けたとき、システムは原則として速やかに受付番号を返さなければならない", "受付番号が 1 つ返る"));
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(
        out.contains("[警告] SPEC-BLUR spec/features/FEAT-0001.yaml:5  REQ-0001-01：ears に、検証できない語があります（「速やかに」「原則として」）"),
        "語が増えたのに、受容が残っています: {out}"
    );
    assert!(!out.contains("AC-0001-01"), "語を無くした then の警告が残っています: {out}");
}

// sdh status：どの変更要求の出典（sources）にも無い観測記録を出す。通しの約束・不変条件・法則に関わるものが先で、その中は番号の順。
// 変更要求が出典に挙げた観測記録は出さない。すべて挙げられていれば、見出しも出さない。
#[test]
fn status_unclaimed_observations() {
    let _l = lock();
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(
        root,
        "spec/contexts/a/model.yaml",
        "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Thing\n    invariants:\n      - { id: INV-0001, statement: x, rationale: y }\n",
    );
    w(
        root,
        "spec/flows/FLOW-0001.yaml",
        "format: sdh/flow@1\nid: FLOW-0001\ntitle: t\ncarries: Money\nsteps:\n  - { context: a }\nend_to_end:\n  - { id: E2E-0001, statement: x, rationale: y }\n",
    );
    w(
        root,
        "spec/laws.yaml",
        "format: sdh/laws@1\nlaws:\n  - id: LAW-0001\n    title: t\n    forbid: { kind: relation, subject: { context: a }, object: { context: a } }\n    rationale: y\n",
    );
    let obs = |n: &str, title: &str, relates: &str| {
        w(root, &format!("spec/observations/OBS-{n}.yaml"), &format!("format: sdh/observation@1\nid: OBS-{n}\ntitle: {title}\nsource: 問い合わせ 2026-10-31\nrelates_to: [{relates}]\n"));
    };
    obs("0001", "集約だけに関わる", "Thing");
    obs("0002", "変更要求が拾った", "E2E-0001");
    obs("0003", "法則に関わる", "LAW-0001");
    obs("0004", "関わる要素が無い", "");
    obs("0005", "約束と不変条件に関わる", "FLOW-0001, E2E-0001, INV-0001");
    obs("10000", "番号が 5 桁", "INV-0001");
    w(root, "spec/changes/CHG-0001.yaml", "format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [OBS-0002, \"課題 12\"]\nkind: modify\naffects: [Thing]\nrationale: r\n");

    let (code, out) = sdh("", &["status", "--root", r]);
    assert_eq!(code, 0, "{out}");
    let head = "どの変更要求の出典（sources）にもなっていない観測記録";
    let list: Vec<&str> = out.lines().skip_while(|l| !l.starts_with(head)).skip(1).collect();
    assert_eq!(
        list,
        [
            "  OBS-0003 法則に関わる（法則 LAW-0001 に関わる）",
            "  OBS-0005 約束と不変条件に関わる（通しの約束 E2E-0001・不変条件 INV-0001 に関わる）",
            "  OBS-10000 番号が 5 桁（不変条件 INV-0001 に関わる）",
            "  OBS-0001 集約だけに関わる",
            "  OBS-0004 関わる要素が無い",
        ],
        "変更要求の出典になっていない観測記録の一覧が違います: {out}"
    );
    // 同じ仕様なら、同じ出力（01 の P4）
    assert_eq!(out, sdh("", &["status", "--root", r]).1);

    // 残りもすべて変更要求の出典にすると、見出しごと出なくなる
    w(
        root,
        "spec/changes/CHG-0002.yaml",
        "format: sdh/change@1\nid: CHG-0002\ntitle: t\nsources: [OBS-0001, OBS-0003, OBS-0004, OBS-0005, OBS-10000]\nkind: modify\naffects: [Thing]\nrationale: r\n",
    );
    let (code, out) = sdh("", &["status", "--root", r]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains(head) && !out.contains("OBS-"), "変更要求の出典になった観測記録が出ています: {out}");

    // 観測記録が無い仕様でも、見出しは出ない
    std::fs::remove_dir_all(root.join("spec/observations")).unwrap();
    std::fs::remove_dir_all(root.join("spec/changes")).unwrap();
    let (code, out) = sdh("", &["status", "--root", r]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains(head), "観測記録が無いのに見出しが出ています: {out}");
}

// 受領証（JUnit の XML）：Java のテストと受入基準を結び付け、テストのコマンドが書いた XML から合否を読む。
// 実行の前からあった古い XML は読まない。
#[test]
fn attest_junit() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    if !has("sh") {
        eprintln!("sh がありません");
        return;
    }
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\ncode:\n  include: [src/**]\n  readers:\n    - { lang: java, by: telescope }\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(
        root,
        "spec/features/FEAT-0001.yaml",
        "format: sdh/feature@1
id: FEAT-0001
title: t
requirements:
  - { id: REQ-0001-01, ears: x, rationale: y }
acceptance:
  - { id: AC-0001-01, requirement: REQ-0001-01, given: a, when: b, then: c }
  - { id: AC-0001-02, requirement: REQ-0001-01, given: a, when: b, then: c }
  - { id: AC-0001-03, requirement: REQ-0001-01, given: a, when: b, then: c }
",
    );
    w(
        root,
        "src/test/java/com/shop/OrderTest.java",
        r#"package com.shop;

import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class OrderTest {
    @Test
    @DisplayName("AC-0001-01 places an order")
    void placesOrder() {}

    @Test
    @DisplayName("AC-0001-02 rounds per line")
    void roundsPerLine() {}

    @Test
    @DisplayName("AC-0001-03 discount")
    void discount() {}
}
"#,
    );
    // 前の実行の残り（すべて落ちた結果）。時刻を古くしておく
    w(
        root,
        "target/surefire-reports/TEST-old.xml",
        r#"<testsuite><testcase name="placesOrder" classname="com.shop.OrderTest"><failure/></testcase></testsuite>"#,
    );
    let past = SystemTime::now() - Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(root.join("target/surefire-reports/TEST-old.xml"))
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_accessed(past).set_modified(past))
        .unwrap();
    w(
        root,
        "fixture.xml",
        r#"<testsuite name="com.shop.OrderTest">
  <testcase name="placesOrder()" classname="com.shop.OrderTest"/>
  <testcase name="roundsPerLine()" classname="com.shop.OrderTest"><failure message="expected 210"/></testcase>
</testsuite>"#,
    );
    git_init(root, "x", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "init"]);
    let (code, out) = sdh(
        "",
        &["attest", "--root", r, "--junit", "target/surefire-reports/*.xml", "--", "sh", "-c", "cp fixture.xml target/surefire-reports/TEST-com.shop.OrderTest.xml"],
    );
    assert!(code != 0, "落ちた受入基準があるのに、受領証が通りました: {out}");
    let mut errs = vec![];
    for want in ["pass 1", "fail 1", "not_run 1", "AC-0001-02：fail", "AC-0001-03：not_run"] {
        if !out.contains(want) {
            errs.push(format!("{want} がありません: {out}"));
        }
    }
    let m = receipts(root);
    let b = std::fs::read_to_string(&m[0]).unwrap();
    if !b.contains(r#""reader": "junit-xml""#) || b.contains("TEST-old.xml") {
        errs.push(format!("受領証の読んだ形・読んだファイルが違います: {b}"));
    }
    // XML を書かないコマンドなら、そう伝える
    let (_, out) = sdh("", &["attest", "--root", r, "--junit", "build/*.xml", "--", "true"]);
    if !out.contains("JUnit の XML が") {
        errs.push(format!("XML が無いことを伝えていません: {out}"));
    }
    assert!(errs.is_empty(), "{}", errs.join("\n"));
}

// 受領証（Go と JUnit の両方）：バックエンドの go test -json（標準出力）と、フロントエンドの JUnit の XML を 1 回で合わせる。
#[test]
fn attest_mixed() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    if !has("sh") {
        eprintln!("sh がありません");
        return;
    }
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(
        root,
        "spec/field.yaml",
        "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\ncode:\n  include: [backend/**, frontend/src/**]\n  readers:\n    - { lang: go, by: telescope }\n    - { lang: typescript, by: telescope }\n",
    );
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(
        root,
        "spec/features/FEAT-0001.yaml",
        "format: sdh/feature@1
id: FEAT-0001
title: t
requirements:
  - { id: REQ-0001-01, ears: x, rationale: y }
acceptance:
  - { id: AC-0001-01, requirement: REQ-0001-01, given: a, when: b, then: c }
  - { id: AC-0001-02, requirement: REQ-0001-01, given: a, when: b, then: c }
",
    );
    w(root, "backend/go.mod", "module example.com/b\n\ngo 1.22\n");
    w(root, "backend/a/a_test.go", "package a\n\nimport \"testing\"\n\n// AC-0001-01\nfunc TestOne(t *testing.T) {}\n");
    w(root, "frontend/src/a.test.ts", "// AC-0001-02\nit(\"shows\", () => {});\n");
    w(root, "gojson.txt", "{\"Action\":\"pass\",\"Test\":\"TestOne\"}\n");
    w(root, "fixture.xml", r#"<testsuites><testsuite name="a"><testcase classname="src/a.test.ts" name="shows"/></testsuite></testsuites>"#);
    git_init(root, "x", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "init"]);
    let (code, out) = sdh("", &["attest", "--root", r, "--junit", "frontend/junit.xml", "--", "sh", "-c", "cat gojson.txt; cp fixture.xml frontend/junit.xml"]);
    assert!(code == 0 && out.contains("pass 2"), "Go と JUnit を合わせた受領証が違います: {out}");
    let m = receipts(root);
    let b = std::fs::read_to_string(&m[0]).unwrap();
    assert!(b.contains(r#""reader": "go-test-json+junit-xml""#), "読んだ形が違います: {b}");
}

// 受容の見直しの期限：sdh accept --until で付け、sdh check --today で渡した日付が期限を過ぎていれば警告に戻る。
// 今日の日付は引数で渡すので、テストを実行する日に左右されない（期限は 2999 年以降の日付にして、sdh accept の「今日より前」の確認にも掛からないようにする）。
#[test]
fn accept_until() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(
        root,
        "spec/features/FEAT-0001.yaml",
        "format: sdh/feature@1\nid: FEAT-0001\ntitle: t\nrequirements:\n  - { id: REQ-0001-01, ears: x, rationale: y }\nacceptance:\n  - { id: AC-0001-01, requirement: REQ-0001-01, given: a, when: b, then: c }\n",
    );
    git_init(root, "dev", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);
    let at = "spec/features/FEAT-0001.yaml:5";
    let accept = |answer: &str, more: &[&str]| {
        let mut args = vec!["accept", "--root", r, "--law", "SPEC-BLUR", "--at", at, "--reason", "次の機能仕様で決める"];
        args.extend_from_slice(more);
        sdh(answer, &args)
    };
    let acceptances = || std::fs::read_to_string(root.join("spec/acceptances.yaml")).unwrap_or_default();

    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(out.contains(&format!("[警告] SPEC-BLUR {at}")), "警告が出ていません: {out}");

    // 日付として読めない期限と、今日より前の期限は、記録しない
    for bad in ["2999-02-30", "2999/12/31", "2000-01-01"] {
        let (code, out) = accept("y\n", &["--until", bad]);
        assert_eq!(code, 2, "--until {bad} を受け付けました: {out}");
    }
    let (_, out) = accept("y\n", &["--until", "2000-01-01"]);
    assert!(out.contains("より前です"), "{out}");
    assert_eq!(acceptances(), "", "誤った期限で記録しました");

    // 期限を付けて受け容れる
    let (code, out) = accept("y\n", &["--until", "2999-12-31"]);
    assert!(code == 0 && out.contains("見直しの期限 2999-12-31"), "{out}");
    assert!(acceptances().contains("      until: \"2999-12-31\"\n"), "{}", acceptances());

    // 今日の日付を渡さないと、期限を確かめない（受容済みのまま出し、未観測に出す）
    let (code, out) = sdh("", &["check", "--root", r]);
    assert!(code == 0 && out.contains("[警告・受容済み（見直しの期限 2999-12-31）] SPEC-BLUR"), "{out}");
    let (_, out) = sdh("", &["check", "--root", r, "--format", "json"]);
    assert!(out.contains("受容の見直しの期限（1 件）") && out.contains("\"accepted_until\": \"2999-12-31\""), "{out}");

    // 期限の当日までは受容済み。未観測にも出ない
    let (_, out) = sdh("", &["check", "--root", r, "--today", "2999-12-31", "--format", "json"]);
    assert!(out.contains("\"accepted\": true") && !out.contains("acceptance_expired") && !out.contains("受容の見直しの期限"), "{out}");

    // 期限の次の日からは警告に戻り、問いも出る。警告なので不合格にはならない。同じ日付なら、何度実行しても同じ結果
    let (code, out) = sdh("", &["check", "--root", r, "--today", "3000-01-01"]);
    assert!(code == 0 && out.contains("[警告・受容の期限切れ（見直しの期限 2999-12-31）] SPEC-BLUR") && out.contains("問い:"), "{out}");
    let (_, json) = sdh("", &["check", "--root", r, "--today", "3000-01-01", "--format", "json"]);
    assert!(json.contains("\"acceptance_expired\": true") && !json.contains("\"accepted\": true"), "{json}");
    assert_eq!(json, sdh("", &["check", "--root", r, "--today", "3000-01-01", "--format", "json"]).1);
    // 基点と比べるときも、同じ日付で確かめる
    let (_, out) = sdh("", &["check", "--root", r, "--base", "HEAD", "--today", "3000-01-01"]);
    assert!(out.contains("[警告・受容の期限切れ（見直しの期限 2999-12-31）]"), "{out}");

    // --today は、桁を揃えた日付だけ
    let (code, out) = sdh("", &["check", "--root", r, "--today", "3000-1-1"]);
    assert!(code == 2 && out.contains("--today は YYYY-MM-DD の日付です"), "{out}");

    // 承認のときも、--today を渡せば、期限を過ぎた受容が警告として出る
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "acceptance"]);
    sdh(&yes_with_reasons(), &["examine", "--root", r, "field"]);
    sdh(&yes_with_reasons(), &["examine", "--root", r, "strategy"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "examinations"]);
    git(root, &["config", "user.email", "rev@example.com"]);
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "model"]);
    assert_eq!(code, 0, "{out}");
    let (_, out) = sdh("n\n", &["approve", "--root", r, "--today", "3000-01-01", "feature"]);
    assert!(out.contains("[警告・受容の期限切れ（見直しの期限 2999-12-31）] SPEC-BLUR") && out.contains("問い:"), "{out}");
    let (_, out) = sdh("n\n", &["approve", "--root", r, "--today", "2999-12-31", "feature"]);
    assert!(out.contains("[受容済み（見直しの期限 2999-12-31）] SPEC-BLUR"), "{out}");

    // 期限のある受容は受け容れ直せる。前の受容は置き換わる（重ならない）
    let (code, out) = accept("y\n", &["--until", "3999-12-31"]);
    assert!(code == 0 && out.contains("[受容済み（見直しの期限 2999-12-31）] SPEC-BLUR"), "{out}");
    let a = acceptances();
    assert!(a.matches("- law:").count() == 1 && a.contains("until: \"3999-12-31\"") && a.contains("by: rev@example.com"), "{a}");
    let (_, out) = sdh("", &["check", "--root", r, "--today", "3000-01-01"]);
    assert!(out.contains("[警告・受容済み（見直しの期限 3999-12-31）]"), "{out}");

    // 期限の無い受容（until を足す前の記録）は、そのまま読めて、いつまでも受容済み。--until を付けなければ受け容れ直せない
    let old: String = a.lines().filter(|l| !l.contains("until:")).map(|l| format!("{l}\n")).collect();
    w(root, "spec/acceptances.yaml", &old);
    let (_, out) = sdh("", &["check", "--root", r, "--today", "3000-01-01", "--format", "json"]);
    assert!(out.contains("\"accepted\": true") && !out.contains("accepted_until") && !out.contains("受容の見直しの期限"), "{out}");
    let (code, out) = accept("y\n", &[]);
    assert!(code == 1 && out.contains("受け容れていない警告で"), "{out}");
    assert_eq!(acceptances(), old);
    let (code, out) = accept("y\n", &["--until", "2999-12-31"]);
    assert!(code == 0 && acceptances().contains("until: \"2999-12-31\""), "{out}");
}

const SOLO_HARNESS: &str = "format: sdh/harness@1\nreview:\n  solo:\n    stages: [model, change]\n    trusted: [dev@example.com]\n";

/// 一人で通す流れの準備：owner が条件（harness.yaml）を置き、dev が仕様を書いて、検査範囲と戦略設計を審査する。
fn solo_setup(root: &Path, harness: &str) {
    w(root, "spec/harness.yaml", harness);
    git_init(root, "owner", "owner@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "harness"]);
    git(root, &["config", "user.email", "dev@example.com"]);
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(root, "spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Thing\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);
    let r = s(root);
    assert_eq!(sdh(&yes_with_reasons(), &["examine", "--root", r, "field"]).0, 0);
    assert_eq!(sdh(&yes_with_reasons(), &["examine", "--root", r, "strategy"]).0, 0);
}

const CLEAN_REVIEW: &str = "reviews:\n  - reviewer: spec-reviewer\n    findings: []\n  - reviewer: domain-reviewer\n    findings:\n      - summary: 集約の名前が広い\n        at: spec/contexts/a/model.yaml:4\n        resolution: declined\n        reason: 業務の言葉のとおり\n  - reviewer: flow-reviewer\n    findings: []\n";

// 一人で通す：条件（review.solo）を満たす工程成果物は、信頼する作者が、AI レビューの記録を付けて、承認の代わりに審査で確かめられる。
#[test]
fn solo_examination() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", ""), ("GITHUB_ACTIONS", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    solo_setup(root, SOLO_HARNESS);
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("model                  審査：まだ") && out.contains("sdh examine model"), "{out}");

    // AI レビューの記録が無ければ、一人では通せない
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "model"]);
    assert!(code != 0 && out.contains("AI レビューの記録がありません"), "{out}");
    // レビュアーが足りない結果・未対応の指摘・理由の無い指摘は受け付けない
    let input = root.join("review.yaml");
    std::fs::write(&input, "reviews:\n  - reviewer: spec-reviewer\n    findings: []\n").unwrap();
    let (code, out) = sdh("", &["review", "--root", r, "--from", s(&input), "model"]);
    assert!(code != 0 && out.contains("domain-reviewer の結果がありません"), "{out}");
    std::fs::write(&input, CLEAN_REVIEW.replace("        reason: 業務の言葉のとおり\n", "")).unwrap();
    let (code, out) = sdh("", &["review", "--root", r, "--from", s(&input), "model"]);
    assert!(code != 0 && out.contains("reason（理由）が要ります"), "{out}");
    std::fs::write(&input, CLEAN_REVIEW.replace("declined", "open")).unwrap();
    let (code, out) = sdh("", &["review", "--root", r, "--from", s(&input), "model"]);
    assert!(code != 0 && out.contains("対処していない AI レビューの指摘が 1 件"), "{out}");
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "model"]);
    assert!(code != 0 && out.contains("対処していない"), "{out}");

    std::fs::write(&input, CLEAN_REVIEW).unwrap();
    let (code, out) = sdh("", &["review", "--root", r, "--from", s(&input), "model"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("1 回目"), "{out}");
    // sdh review が書いた記録（spec/reviews/）は、決まった置き場所として扱う（#27）
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(!out.contains("spec/reviews/model.yaml"), "AI レビューの記録を置き場所の違反にしました: {out}");

    // 信頼する作者の一覧に無い人は、一人では通せない
    git(root, &["config", "user.email", "guest@example.com"]);
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "model"]);
    assert!(code != 0 && out.contains("信頼する作者の一覧"), "{out}");
    git(root, &["config", "user.email", "dev@example.com"]);

    // 書いた本人が審査で通せる。直さずに残した指摘を示す
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "model"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("■ 一人で通す") && out.contains("[直さないとした] domain-reviewer") && out.contains("業務の言葉のとおり"), "{out}");
    assert!(root.join("spec/examinations/model.yaml").exists());
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("model                  審査：有効") && out.contains("一人で通した工程成果物：1 件（model）"), "{out}");
    git(root, &["add", "spec"]);
    git(root, &["commit", "-q", "-m", "solo"]);
    let (code, out) = sdh("", &["ci", "signoffs", "--root", r]);
    assert_eq!(code, 0, "正しく一人で通した記録で CI が落ちます: {out}");

    // 中身を直すと、審査は失効し、AI レビューもやり直しになる（2 回目）
    w(root, "spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Item\n");
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "model"]);
    assert!(code != 0 && out.contains("内容が変わっています"), "{out}");
    let (code, out) = sdh("", &["review", "--root", r, "--from", s(&input), "model"]);
    assert_eq!(code, 0, "{out}");
    // 前のレビューの中身は審査済みなので、新しい変更の 1 回目として数え直す
    assert!(out.contains("1 回目"), "{out}");
    w(root, "spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Goods\n");
    let (_, out) = sdh("", &["review", "--root", r, "--from", s(&input), "model"]);
    assert!(out.contains("2 回目"), "{out}");

    // 必ず承認が要るファイルを含めば、審査の記録があっても足りない
    w(root, "spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Thing\n");
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("model                  審査：有効"), "{out}");
    w(root, "spec/harness.yaml", &format!("{SOLO_HARNESS}    always_approve: [\"spec/contexts/a/**\"]\n"));
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("model                  承認：失効（審査の記録はあるが、承認が要る") && out.contains("always_approve"), "{out}");
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "model"]);
    assert!(code != 0 && out.contains("一人で通す条件") && out.contains("spec/contexts/a/model.yaml"), "{out}");
    // 一人で通した人が、同じ範囲で条件を変えると、CI が止める
    w(root, "spec/harness.yaml", &format!("{SOLO_HARNESS}    max_contexts: 2\n"));
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "loosen"]);
    let (code, out) = sdh("", &["ci", "signoffs", "--root", r]);
    assert!(code != 0 && out.contains("spec/harness.yaml（一人で通す条件のあるファイル）を変えています"), "{out}");
}

// 一人で通せない条件：決まりが無い、工程が入っていない、コンテキストをまたぐ、戻し方が無い、不備の訂正が多い、レビューが収束しない。
#[test]
fn solo_tiers() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", "")]);
    // 決まりが無ければ、これまでどおり承認
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    solo_setup(root, "format: sdh/harness@1\n");
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "model"]);
    assert!(code != 0 && out.contains("承認で確認します"), "{out}");
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("model                  承認：まだ") && !out.contains("一人で通"), "{out}");

    // 工程が入っていない
    w(root, "spec/harness.yaml", "format: sdh/harness@1\nreview:\n  solo:\n    stages: [feature]\n    trusted: [dev@example.com]\n");
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "model"]);
    assert!(code != 0 && out.contains("review.solo.stages"), "{out}");

    // コンテキストをまたぐ（既定の上限は 1）
    w(root, "spec/harness.yaml", SOLO_HARNESS);
    w(root, "spec/contexts/b/model.yaml", "format: sdh/model@1\ncontext: b\n");
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("model：2 個のコンテキストにまたがる（上限 1）：a・b"), "{out}");
    std::fs::remove_dir_all(root.join("spec/contexts/b")).unwrap();

    // 変更要求：戻し方が無ければ承認。書けば審査でよい。不備の訂正が上限を超えて溜まった要素は承認に戻る
    let chg = |id: &str, extra: &str| format!("format: sdh/change@1\nid: {id}\ntitle: t\nsources: [issue-1]\nkind: modify\naffects: [a]\n{extra}rationale: r\n");
    w(root, "spec/changes/CHG-0001.yaml", &chg("CHG-0001", ""));
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("change:CHG-0001：変更要求に、ロールバックの手順（rollback）が書かれていない"), "{out}");
    w(root, "spec/changes/CHG-0001.yaml", &chg("CHG-0001", "rollback: 前の版に戻す\n"));
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("change:CHG-0001        審査：まだ"), "{out}");
    w(root, "spec/changes/CHG-0002.yaml", &chg("CHG-0002", "cause: correction\nrollback: 前の版に戻す\n"));
    w(root, "spec/harness.yaml", &format!("{SOLO_HARNESS}    max_corrections: 0\n"));
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("change:CHG-0001：不備の訂正（cause: correction）の変更要求が 1 件ある（上限 0）：CHG-0002"), "{out}");
    // 自分自身は数えない
    assert!(out.contains("change:CHG-0002        審査：まだ"), "{out}");

    // AI レビューが上限の回数で収束しなければ、承認に戻る
    w(root, "spec/harness.yaml", &format!("{SOLO_HARNESS}    max_rounds: 1\n"));
    let input = root.join("review.yaml");
    std::fs::write(&input, CLEAN_REVIEW).unwrap();
    assert_eq!(sdh("", &["review", "--root", r, "--from", s(&input), "model"]).0, 0);
    w(root, "spec/contexts/a/model.yaml", "format: sdh/model@1\ncontext: a\naggregates:\n  - name: Item\n");
    let (_, out) = sdh("", &["review", "--root", r, "--from", s(&input), "model"]);
    assert!(out.contains("2 回目") && out.contains("まだ収束していない（上限 1 回）"), "{out}");

    // 条件の値の誤りは、形の誤りとして出る
    w(root, "spec/harness.yaml", "format: sdh/harness@1\nreview:\n  solo:\n    stages: [field]\n    trusted: [dev@example.com]\n    max_rounds: -1\n");
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(out.contains("review.solo.stages の") && out.contains("review.solo.max_rounds は 0 以上"), "{out}");
}

// 確かめの回数と見直し：前の工程を確かめた回数が目安（2 回）に達したら、前の工程の直しを後の工程の確かめにまとめる。
// 回数や重さが目安を超えたら見直しを提案する（強制はしない）。見直すと、その工程から後の回数は 0 に戻る。
#[test]
fn rounds_fold_and_restart() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", ""), ("GITHUB_ACTIONS", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    solo_setup(root, "format: sdh/harness@1\n");
    let commit = |m: &str| {
        git(root, &["add", "."]);
        git(root, &["commit", "-q", "-m", m]);
    };
    let field = |n: u32| {
        let laws = if n % 2 == 0 { "[builtin/*]" } else { "[\"builtin/*\"]" };
        w(root, "spec/field.yaml", &format!("format: sdh/field@1\ncontexts: [a]\nlaws: {laws}\n# {n}\n"));
    };
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default();
    assert!(read("spec/examinations/field.yaml").contains("round: 1\nepoch: 0\n"), "{}", read("spec/examinations/field.yaml"));

    // 2 回目までは、前の工程を工程ごとに確かめる（まだまとめられない）
    field(1);
    commit("field 1");
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "strategy"]);
    assert!(code != 0 && out.contains("前の工程 field の審査が有効ではありません"), "{out}");
    assert_eq!(sdh(&yes_with_reasons(), &["examine", "--root", r, "field"]).0, 0);
    // 戦略設計の中身は変わっていないので、検査範囲を確かめ直せば戦略設計の審査も有効に戻る（確かめ直すことはない）
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "strategy"]);
    assert!(code != 0 && out.contains("工程成果物 strategy の審査は有効です"), "{out}");
    assert!(read("spec/examinations/field.yaml").contains("round: 2\n"));
    commit("signoffs 2");

    // 3 回目の直し：検査範囲は 2 回確かめたので、今進めている戦術設計の承認にまとめられる
    field(2);
    commit("field 2");
    // まとめられる間は、AI が戦術設計を書くことをフックが止めない
    let hook_write = |p: &str| {
        let j = format!("{{\"cwd\":{:?},\"tool_name\":\"Write\",\"tool_input\":{{\"file_path\":{:?}}}}}", r, root.join(p).to_str().unwrap());
        sdh(&j, &["hook", "pre-tool-use"]).1
    };
    assert!(!hook_write("spec/contexts/a/model.yaml").contains("deny"), "まとめられるのに止めました");
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("field の修正は、model の確認にまとめられます") && out.contains("field を 3 回目として確認することもできます"), "{out}");
    assert!(out.contains("見直しの提案（model の確認"), "{out}");
    // AI の合議に任されている間は、見直しを人に尋ねず、このまま確かめて進むと出す
    assert_eq!(sdh("", &["new", "story", "--root", r, "--as", "司書", "--want", "期限切れを毎朝見たい", "--so-that", "督促を漏れなくするため"]).0, 0);
    let (code, out) = sdh("", &["delegate", "--root", r, "--story", "STORY-0001", "-y"]);
    assert_eq!(code, 0, "{out}");
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("AI の合議に任されているので、見直さずにこのまま確認して進みます") && !out.contains("見直しの提案"), "{out}");
    assert_eq!(sdh("", &["delegate", "--root", r, "--revoke", "-y"]).0, 0);
    std::fs::remove_file(root.join("spec/delegations.yaml")).unwrap();
    std::fs::remove_dir_all(root.join("spec/stories")).unwrap();
    git(root, &["config", "user.email", "rev@example.com"]);
    let (code, out) = sdh(&yes_with_reasons(), &["approve", "--root", r, "model"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("■ まとめて確認する前の工程") && out.contains("field（これまで 2 回確認した"), "{out}");
    assert!(out.contains("[目安を超えた] 1 回の確認に入る工程：3 工程（field・strategy・model"), "{out}");
    assert!(out.contains("sdh restart field --reason"), "{out}");
    assert!(out.contains("前回の確認からの差分：") && out.contains("主要な要素（コンテキスト・集約・流れ）の追加・削除：0%"), "{out}");
    let f = read("spec/examinations/field.yaml");
    assert!(f.contains("by: rev@example.com") && f.contains("round: 2\n") && f.contains("via: model"), "{f}");
    assert!(read("spec/approvals/model.yaml").contains("round: 1\n"));
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("field                  審査：有効　確認した回数：見直しの後 2 回") && out.contains("model                  承認：有効"), "{out}");
    commit("folded");

    // 目安は強制ではない：検査範囲を 3 回目として確かめることもできる（提案は出す）
    git(root, &["config", "user.email", "dev@example.com"]);
    field(3);
    commit("field 3");
    let (code, out) = sdh("n\n", &["examine", "--root", r, "field"]);
    assert!(code != 0 && out.contains("[目安を超えた] field を確認するのは、見直しの後 3 回目（目安 2 回まで）"), "{out}");

    // 見直す：直しの起点（field）から。その工程から後の回数は 0 に戻り、まとめられなくなる
    let (code, out) = sdh("y\n", &["restart", "--root", r, "--reason", "検査範囲の前提が崩れた"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("工程を field から一から見直します") && out.contains("field：これまで 2 回 → 0 回にする"), "{out}");
    assert!(read("spec/restarts.yaml").contains("from: field\n      reason: 検査範囲の前提が崩れた\n"));
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("確認した回数：見直しの後 0 回") && !out.contains("まとめられます"), "{out}");
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(!out.contains("spec/restarts.yaml"), "見直しの記録を置き場所の違反にしました: {out}");
    // 見直した後は、工程ごとに確かめる。前の工程が失効したままでは、後の工程の成果物を書けない
    assert!(hook_write("spec/contexts/a/model.yaml").contains("deny"), "見直した後なのに止めませんでした");
    assert_eq!(sdh(&yes_with_reasons(), &["examine", "--root", r, "field"]).0, 0);
    assert!(read("spec/examinations/field.yaml").contains("round: 1\nepoch: 1\n"));

    // 理由の無い見直し・AI のセッションからの見直しは受け付けない
    assert_eq!(sdh("y\n", &["restart", "--root", r, "model"]).0, 2);
    // 工程を --reason より前に書いても読む（使い方の表示どおりの順）。ここでは確認で n と答えてやめる
    let (code, out) = sdh("n\n", &["restart", "--root", r, "model", "--reason", "WSL の判定をやめる"]);
    assert!(code == 1 && out.contains("工程を model から一から見直します") && out.contains("やめました"), "{out}");
    assert_eq!(run_with(&["restart", "--root", r, "--reason", "x"], "y\n", &|| Err("denied".into())).0, 2);
}

// 作業が終わった後（verify を確かめた後）に始めた作業では、すべての工程の回数を 0 から数える。
// 機能を足すために検査範囲を直したとき、検査範囲の審査は 2 回目ではなく 1 回目になる。
#[test]
fn rounds_reset_after_completion() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", ""), ("GITHUB_ACTIONS", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    solo_setup(root, "format: sdh/harness@1\n");
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default();
    let commit = |m: &str| {
        git(root, &["add", "."]);
        git(root, &["commit", "-q", "-m", m]);
    };
    // 前の作業：検査範囲を 1 回確かめ、verify の承認で作業が終わった（記録の日時だけを前の日に置く）
    let f = read("spec/examinations/field.yaml");
    assert!(f.contains("round: 1\n"), "{f}");
    let at = f.lines().find(|l| l.starts_with("at: ")).unwrap().to_string();
    w(root, "spec/examinations/field.yaml", &f.replace(&at, "at: \"2026-01-01T10:00:00+09:00\""));
    w(
        root,
        "spec/approvals/verify.yaml",
        "format: sdh/signoff@1\nkind: approval\nbundle: verify\nby: rev@example.com\nat: \"2026-01-02T10:00:00+09:00\"\ntool_version: 0.3.0\nfiles: []\nround: 1\nepoch: 0\n",
    );
    commit("前の作業が終わった");

    // 機能を足すために検査範囲を直す：前の作業の回数は持ち越さない
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n# 機能を足す\n");
    commit("field");
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("spec/field.yaml）　確認した回数：見直しの後 0 回"), "{out}");
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "field"]);
    assert_eq!(code, 0, "{out}");
    assert!(read("spec/examinations/field.yaml").contains("round: 1\n"), "{}", read("spec/examinations/field.yaml"));
    commit("field 1");

    // 新しい作業の中で、もう一度直せば 2 回目
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n# 機能を足す 2\n");
    commit("field 2");
    assert_eq!(sdh(&yes_with_reasons(), &["examine", "--root", r, "field"]).0, 0);
    assert!(read("spec/examinations/field.yaml").contains("round: 2\n"), "{}", read("spec/examinations/field.yaml"));
}

// sdh contract はファイルごとの約束を出し、sdh check --format sarif は SARIF 2.1.0 を出す。
#[test]
fn contract_and_sarif() {
    let _l = lock();
    let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance/testdata/cases/21-decisions/input");
    let r = s(&input);
    let (code, out) = sdh("", &["contract", "--root", r, "src/ordering/domain/order.go"]);
    assert_eq!(code, 0, "{out}");
    for want in ["コンテキスト ordering・層 domain", "[CONTEXT-BOUNDARY]", "集約 Coupon", "ADR-0001", "ADR-0002"] {
        assert!(out.contains(want), "{want} がありません:\n{out}");
    }
    assert!(!out.contains("ADR-0003"), "決済の層の ADR が注文のファイルに出ています:\n{out}");
    let (code, out) = sdh("", &["contract", "--root", r]);
    assert_eq!(code, 2, "ファイルを渡さなければ使い方の誤りです: {out}");
    let (code, out) = sdh("", &["check", "--root", r, "--format", "sarif"]);
    assert_eq!(code, 1, "不合格の終了コードは、形を変えても同じです: {out}");
    let v = sdh::gojson::parse(&out).expect("SARIF が JSON として読めません");
    assert_eq!(v.get("version").and_then(|x| x.as_str()), Some("2.1.0"));
    assert!(out.contains("\"ruleId\": \"CONTEXT-BOUNDARY\"") && out.contains("ADR-0001"), "{out}");
}

// ---- ストーリー・AI に任せる審査と承認・デモ ----

fn votes(approve: usize) -> String {
    let stances = ["advocate", "advocate", "neutral", "skeptic", "skeptic"];
    let mut s = "votes:\n".to_string();
    for (i, st) in stances.iter().enumerate() {
        let v = if i < approve { "approve" } else { "reject" };
        s += &format!("  - {{ panelist: {st}-{i}, stance: {st}, vote: {v}, reason: ストーリーに照らした理由{i} }}\n");
    }
    s
}

/// 合議にかける。残った要判断事項の理由が要ると言われたら、その鍵に理由を付けてかけ直す。
fn panel(root: &Path, approve: usize, bundle: &str) -> (i32, String) {
    let r = s(root);
    let f = root.join(".sdh/log/votes.yaml");
    w(root, ".sdh/log/votes.yaml", &votes(approve));
    let (code, out) = sdh("", &["panel", "--root", r, "--from", s(&f), bundle]);
    if code == 0 || !out.contains("items に無い") {
        return (code, out);
    }
    let mut items = "items:\n".to_string();
    for l in out.lines().filter_map(|l| l.trim().strip_prefix("- ")) {
        let key = l.split('（').next().unwrap_or("");
        items += &format!("  - {{ key: \"{key}\", reason: 合議でそのままでよいとした }}\n");
    }
    w(root, ".sdh/log/votes.yaml", &(votes(approve) + &items));
    sdh("", &["panel", "--root", r, "--from", s(&f), bundle])
}

// 人が端末で任せたときだけ、AI の合議（5 体の多数決）で審査・承認を記録できる。過半数に届かなければ記録しない。
// 合議で書いた記録は、CI が委任と票から確かめ直す。
#[test]
fn delegate_and_panel() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", ""), ("GITHUB_ACTIONS", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    git_init(root, "dev", "dev@example.com");
    let (code, out) = sdh("", &["new", "story", "--root", r, "--as", "図書館の司書", "--want", "期限切れの貸出を毎朝一覧で見たい", "--so-that", "督促の電話を漏れなくかけられるから"]);
    assert_eq!(code, 0, "{out}");
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(!out.contains("spec/stories"), "ストーリーのひな型で指摘が出ます: {out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);

    // 任されていなければ、合議は使えない
    let (code, out) = panel(root, 5, "field");
    assert!(code != 0 && out.contains("任されていません"), "{out}");
    // 任せるのは人の端末だけ
    let (code, out) = run_with(&["delegate", "--root", r, "--story", "STORY-0001", "-y"], "", &|| Err("人の端末ではありません".into()));
    assert!(code != 0 && out.contains("人の端末"), "{out}");
    let (code, out) = sdh("", &["delegate", "--root", r, "--story", "STORY-9999", "-y"]);
    assert!(code != 0 && out.contains("ありません"), "{out}");
    let (code, out) = sdh("", &["delegate", "--root", r, "--story", "STORY-0001", "-y"]);
    assert_eq!(code, 0, "{out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "delegate"]);
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("AI の合議") && out.contains("STORY-0001"), "{out}");

    // 過半数（3 票）で通る。2 票では通らず、記録しない
    let (code, out) = panel(root, 3, "field");
    assert_eq!(code, 0, "{out}");
    let rec = std::fs::read_to_string(root.join("spec/examinations/field.yaml")).unwrap();
    assert!(rec.contains("by: ai-panel"), "{rec}");
    let (code, out) = panel(root, 2, "strategy");
    assert!(code != 0 && out.contains("通りませんでした"), "{out}");
    assert!(!root.join("spec/examinations/strategy.yaml").exists());
    let p = std::fs::read_to_string(root.join("spec/panels/strategy.yaml")).unwrap();
    assert!(p.contains("result: rejected") && p.contains("round: 1"), "{p}");
    // 構成が違う票は数えない
    w(root, ".sdh/log/bad.yaml", &votes(5).replace("stance: skeptic", "stance: advocate"));
    let (code, out) = sdh("", &["panel", "--root", r, "--from", s(&root.join(".sdh/log/bad.yaml")), "strategy"]);
    assert!(code != 0 && out.contains("advocate"), "{out}");
    let (code, out) = panel(root, 4, "strategy");
    assert_eq!(code, 0, "{out}");
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("AI の合議で確認した"), "{out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "panel"]);
    let (code, out) = sdh("", &["ci", "signoffs", "--root", r]);
    assert_eq!(code, 0, "正しい合議の記録で CI が落ちます: {out}");

    // 票を書き換えて（反対を賛成に）コミットしても、記録と票の中身や数が合わなければ CI が止める
    let p = std::fs::read_to_string(root.join("spec/panels/strategy.yaml")).unwrap();
    w(root, "spec/panels/strategy.yaml", &p.replace("vote: approve", "vote: reject"));
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "forged"]);
    let rec = std::fs::read_to_string(root.join("spec/examinations/strategy.yaml")).unwrap();
    w(root, "spec/examinations/strategy.yaml", &format!("{rec}\n"));
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "touch record"]);
    let (code, out) = sdh("", &["ci", "signoffs", "--root", r]);
    assert!(code != 0 && out.contains("過半数"), "書き換えた票を見逃しました: {out}");

    // やめた後は、合議は使えない
    let (code, out) = sdh("", &["delegate", "--root", r, "--revoke", "-y"]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = panel(root, 5, "model");
    assert!(code != 0 && out.contains("任されていません"), "{out}");
}

// ストーリーから、機能・要求・受入基準・コンテキスト・流れ・変更要求へのつながりを木にして出す。
#[test]
fn story_tree() {
    let _l = lock();
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [lending]\nlaws: [SPEC-*]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: lending }\n");
    w(root, "spec/contexts/lending/model.yaml", "format: sdh/model@1\ncontext: lending\naggregates:\n  - name: Loan\n");
    w(root, "spec/stories/STORY-0001.yaml", "format: sdh/story@1\nid: STORY-0001\nas: 司書\nwant: 期限切れを毎朝見たい\nso_that: 督促を漏れなくするため\n");
    w(
        root,
        "spec/features/FEAT-0001.yaml",
        "format: sdh/feature@1\nid: FEAT-0001\ntitle: 期限切れの一覧\nstories: [STORY-0001]\nrequirements:\n  - id: REQ-0001-01\n    ears: 朝の一覧を開いたとき、システムは期限切れの貸出を出さなければならない\n    rationale: 督促のため\n    touches: { context: lending, elements: [Loan] }\nacceptance:\n  - { id: AC-0001-01, requirement: REQ-0001-01, given: 期限切れが 1 件, when: 開く, then: 1 件出る }\n",
    );
    w(root, "spec/features/FEAT-0002.yaml", "format: sdh/feature@1\nid: FEAT-0002\ntitle: 孤立\nrequirements:\n  - { id: REQ-0002-01, ears: x, rationale: y }\nacceptance:\n  - { id: AC-0002-01, requirement: REQ-0002-01, given: a, when: b, then: c }\n");
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(!out.contains("ストーリー STORY"), "{out}");
    let (code, out) = sdh("", &["story", "tree", "--root", r]);
    assert_eq!(code, 0, "{out}");
    for want in ["ストーリー STORY-0001", "├─ 機能 FEAT-0001", "要求 REQ-0001-01", "受入基準 AC-0001-01", "コンテキスト lending", "要素 Loan", "ストーリーに関連していないもの", "機能 FEAT-0002"] {
        assert!(out.contains(want), "{want} がありません: {out}");
    }
    let (_, out) = sdh("", &["story", "tree", "--root", r, "--format", "mermaid", "STORY-0001"]);
    assert!(out.starts_with("flowchart LR") && !out.contains("FEAT-0002"), "{out}");
    // 無いストーリーを指すと、check が止める
    w(root, "spec/features/FEAT-0002.yaml", "format: sdh/feature@1\nid: FEAT-0002\ntitle: 孤立\nstories: [STORY-0009]\nrequirements:\n  - { id: REQ-0002-01, ears: x, rationale: y }\nacceptance:\n  - { id: AC-0002-01, requirement: REQ-0002-01, given: a, when: b, then: c }\n");
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(out.contains("ストーリー \"STORY-0009\" はありません") || out.contains("STORY-0009"), "{out}");
}

// デモの台本から HTML を作り、台本を変えたら古いと分かる。
#[test]
fn demo_build_and_check() {
    let _l = lock();
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [SPEC-*]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(root, "spec/stories/STORY-0001.yaml", "format: sdh/story@1\nid: STORY-0001\nas: 司書\nwant: 期限切れを毎朝見たい\nso_that: 督促を漏れなくするため\n");
    let script = "format: sdh/demo@1\nkind: full\nstory: STORY-0001\ntitle: 貸出管理のお披露目\nsummary: 毎朝の一覧ができました\nscenes:\n  - title: 一覧を開く\n    narration: 朝、一覧を開くと、期限切れの貸出が並びます。\n    points: [期限切れだけが出る]\n    screen: { kind: html, body: \"<h1>期限切れ 3 件</h1>\" }\n  - title: 端末から\n    narration: コマンドでも出せます。\n    screen: { kind: terminal, body: \"$ lend overdue\\n3 件\" }\n";
    w(root, "demo/full.yaml", script);
    let (code, out) = sdh("", &["demo", "--root", r, "--check", "--no-voice"]);
    assert!(code != 0 && out.contains("ありません"), "{out}");
    let (code, out) = sdh("", &["demo", "--root", r, "--no-voice"]);
    assert_eq!(code, 0, "{out}");
    let html = std::fs::read_to_string(root.join("demo/full.html")).unwrap();
    assert!(html.contains("貸出管理のお披露目") && !html.contains("司書") && html.contains("期限切れの貸出が並びます") && html.contains("lend overdue") && html.contains("sandbox"), "{html}");
    let (code, out) = sdh("", &["demo", "--root", r, "--check", "--no-voice"]);
    assert_eq!(code, 0, "{out}");
    // 音声が無ければ、--check（音声も確かめる）は止める
    let (code, out) = sdh("", &["demo", "--root", r, "--check"]);
    assert!(code != 0 && out.contains("音声"), "{out}");
    assert!(html.contains("VOICEVOX:四国めたん"), "既定の声のクレジットがありません");
    w(root, "demo/full.yaml", &script.replace("毎朝の一覧", "朝の一覧"));
    let (code, out) = sdh("", &["demo", "--root", r, "--check", "--no-voice"]);
    assert!(code != 0 && out.contains("古い"), "{out}");
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("demo/full.html が台本より古い"), "{out}");
    // 変更のデモは、変更要求を指す。script を書いた画面の写しは受け付けない
    w(root, "demo/change-CHG-0001.yaml", "format: sdh/demo@1\nkind: change\nchange: CHG-0001\ntitle: t\nscenes:\n  - { title: a, narration: b, screen: { kind: html, body: \"<script>x</script>\" } }\n");
    let (code, out) = sdh("", &["demo", "--root", r, "--no-voice", "demo/change-CHG-0001.yaml"]);
    assert!(code != 0 && out.contains("変更要求 CHG-0001 はありません") && out.contains("script"), "{out}");
    // 利用規約を確かめていない声は使えない
    w(root, "demo/full.yaml", &script.replace("title: 貸出管理のお披露目", "title: 貸出管理のお披露目\nvoice: { speaker: 99, credit: \"VOICEVOX:だれか\" }"));
    let (code, out) = sdh("", &["demo", "--root", r, "--no-voice", "demo/full.yaml"]);
    assert!(code != 0 && out.contains("利用規約"), "{out}");
}

// 受入基準の ID にキーワードが付いていても（AC-0001-01-ONE）、番号だけを書いたテストは同じ受入基準を指す（#67）。
#[test]
fn ac_test_matches_ids_with_keywords() {
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\ncode:\n  include: [src/**]\n  readers:\n    - { lang: go, by: telescope }\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(
        root,
        "spec/features/FEAT-0001-ONE.yaml",
        "format: sdh/feature@1\nid: FEAT-0001-ONE\ntitle: t\nrequirements:\n  - { id: REQ-0001-01-ONE, ears: x, rationale: y }\nacceptance:\n  - { id: AC-0001-01-ONE, requirement: REQ-0001-01-ONE, given: a, when: b, then: c }\n",
    );
    w(root, "src/a_test.go", "package a\n\nimport \"testing\"\n\nfunc TestAC_0001_01_One(t *testing.T) {}\n\nfunc TestAC_0009_01_Gone(t *testing.T) {}\n");
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(!out.contains("仕様に無い受入基準 AC-0001-01 "), "正しいテストに警告しました: {out}");
    assert!(out.contains("仕様に無い受入基準 AC-0009-01 "), "仕様に無い受入基準を指すテストを見逃しました: {out}");
}

/// 総点検（0.9.15）の準備：Go の案件を dir に作る。
fn audit_project(dir: &Path) {
    let w = |rel: &str, text: &str| {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w("spec/harness.yaml", "format: sdh/harness@1\n");
    w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\ncode:\n  include: [src/**]\n  readers:\n    - { lang: go, by: telescope }\n");
    w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    w(
        "spec/features/FEAT-0001-ONE.yaml",
        "format: sdh/feature@1\nid: FEAT-0001-ONE\ntitle: t\npurpose: p\nstatus: live\nrequirements:\n  - { id: REQ-0001-01-ONE, ears: x, rationale: y }\nacceptance:\n  - { id: AC-0001-01-ONE, requirement: REQ-0001-01-ONE, given: a, when: b, then: c }\n  - { id: AC-0001-02-TWO, requirement: REQ-0001-01-ONE, given: a, when: b, then: c }\n  - { id: AC-0001-03-THREE, requirement: REQ-0001-01-ONE, given: a, when: b, then: c }\n",
    );
    w("go.mod", "module example.com/t // 行末のコメント\n\ngo 1.22\n");
    w("src/a/a_test.go", "package a\n\nimport \"testing\"\n\nfunc TestAC_0001_01_One(t *testing.T) { t.Logf(\"実際: 1\") }\n\n// AC-0001-02-TWO・AC-0001-03-THREEの確認\nfunc TestAC_0001_02_03_Both(t *testing.T) { t.Logf(\"実際: 2\") }\n");
}

fn audit_commit(top: &Path) {
    git(top, &["add", "-A"]);
    git(top, &["commit", "-q", "-m", "x"]);
}

// #73：1 つのテストで複数の受入基準を確認しても、どれも「実際の値の記録あり」になる。
// 案件がリポジトリの途中のフォルダーにあっても、受領証をコミットした後・2 回目の sdh attest の後も、受領証が使える。
#[test]
fn attest_links_and_receipt_in_subdirectory() {
    if !has("git") || !has("go") {
        return;
    }
    let _l = lock();
    for sub in ["", "proj"] {
        let tmp = TempDir::new("sdh-audit-").unwrap();
        let (top, root) = (tmp.path(), if sub.is_empty() { tmp.path().to_path_buf() } else { tmp.path().join(sub) });
        audit_project(&root);
        git(top, &["init", "-q"]);
        git(top, &["config", "user.email", "a@example.invalid"]);
        git(top, &["config", "user.name", "a"]);
        audit_commit(top);
        let r = root.to_str().unwrap();
        for _ in 0..2 {
            let (code, out) = sdh("", &["attest", "--root", r, "--", "go", "test", "-json", "./..."]);
            assert_eq!(code, 0, "{out}");
            assert!(out.contains("受入基準 3 件のうち 3 件") && !out.contains("[注意]"), "{sub}: {out}");
        }
        audit_commit(top);
        let (code, out) = sdh("", &["recheck", "--root", r]);
        assert_eq!(code, 0, "{sub}: {out}");
        // コードを変えたら、受領証は使えない
        std::fs::write(root.join("src/a/new.go"), "package a\n").unwrap();
        let (_, out) = sdh("", &["attest", "--root", r, "--", "go", "test", "-json", "./..."]);
        assert!(out.contains("[注意] コミットしていない変更がある") && out.contains("src/a/new.go"), "{out}");
    }
}

// CI は、途中のフォルダーの案件の記録も、マージコミットの中で足した記録も検査する。
#[test]
fn ci_checks_records_in_subdirectory_and_merge() {
    if !has("git") {
        return;
    }
    let _l = lock();
    for sub in ["", "proj"] {
        let tmp = TempDir::new("sdh-audit-").unwrap();
        let (top, root) = (tmp.path(), if sub.is_empty() { tmp.path().to_path_buf() } else { tmp.path().join(sub) });
        audit_project(&root);
        git(top, &["init", "-q", "-b", "main"]);
        git(top, &["config", "user.email", "a@example.invalid"]);
        git(top, &["config", "user.name", "a"]);
        audit_commit(top);
        git(top, &["checkout", "-q", "-b", "b"]);
        std::fs::write(top.join("b.txt"), "b").unwrap();
        audit_commit(top);
        git(top, &["checkout", "-q", "main"]);
        std::fs::write(top.join("m.txt"), "m").unwrap();
        audit_commit(top);
        let r = root.to_str().unwrap();
        assert_eq!(sdh("", &["ci", "signoffs", "--root", r]).0, 0);
        git(top, &["merge", "-q", "--no-commit", "--no-ff", "b"]);
        std::fs::create_dir_all(root.join("spec/examinations")).unwrap();
        std::fs::write(root.join("spec/examinations/field.yaml"), "x: 1\n").unwrap();
        audit_commit(top);
        let (code, out) = sdh("", &["ci", "signoffs", "--root", r]);
        assert_eq!(code, 1, "{sub}: {out}");
        assert!(out.contains("spec/examinations/field.yaml"), "{out}");
    }
}

// 基点の取り出しは、export-ignore のファイルも含む。稼働中の仕様は、変えたところの ID を affects に書けば変えてよい。
#[test]
fn base_includes_export_ignore_and_affects_names_parts() {
    if !has("git") {
        return;
    }
    let _l = lock();
    let tmp = TempDir::new("sdh-audit-").unwrap();
    let root = tmp.path();
    audit_project(root);
    std::fs::write(root.join(".gitattributes"), "/src export-ignore\n").unwrap();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.email", "a@example.invalid"]);
    git(root, &["config", "user.name", "a"]);
    audit_commit(root);
    let r = root.to_str().unwrap();
    let check = || sdh("", &["check", "--root", r, "--base", "HEAD", "--new-only"]).1;
    let test = root.join("src/a/a_test.go");
    let body = std::fs::read_to_string(&test).unwrap();
    std::fs::remove_file(&test).unwrap();
    std::fs::write(root.join("src/a/a.go"), "package a\n").unwrap();
    assert!(check().contains("AC-TEST"), "{}", check());
    std::fs::write(&test, body).unwrap();
    // 受入基準を変える
    let feat = root.join("spec/features/FEAT-0001-ONE.yaml");
    let text = std::fs::read_to_string(&feat).unwrap();
    std::fs::write(&feat, text.replacen("then: c", "then: d", 1)).unwrap();
    assert!(check().contains("稼働中の AC-0001-01-ONE が、変更要求なしに変わっています"), "{}", check());
    std::fs::create_dir_all(root.join("spec/changes")).unwrap();
    let chg = |a: &str| {
        std::fs::write(root.join("spec/changes/CHG-0001.yaml"), format!("format: sdh/change@1\nid: CHG-0001\ntitle: t\nsources: [\"#1\"]\nkind: modify\naffects: [{a}]\nrationale: r\n")).unwrap();
    };
    chg("AC-0001-02-TWO");
    assert!(check().contains("SPEC-LIVE-CHANGE"), "別の受入基準を書いても、許さない");
    for a in ["AC-0001-01-ONE", "REQ-0001-01-ONE", "FEAT-0001-ONE"] {
        chg(a);
        assert!(!check().contains("SPEC-LIVE-CHANGE"), "{a}: {}", check());
    }
    // 稼働中の機能仕様に受入基準を足すのも、変更要求が要る
    std::fs::remove_file(root.join("spec/changes/CHG-0001.yaml")).unwrap();
    let added = format!("{text}  - {{ id: AC-0001-04-FOUR, requirement: REQ-0001-01-ONE, given: a, when: b, then: c }}\n");
    std::fs::write(&feat, &added).unwrap();
    assert!(check().contains("稼働中の FEAT-0001-ONE が、変更要求なしに変わっています（AC-0001-04-FOUR を追加）"), "{}", check());
    chg("AC-0001-04-FOUR");
    assert!(!check().contains("SPEC-LIVE-CHANGE"), "{}", check());
    std::fs::write(&feat, &text).unwrap();
    // 当たる法則の無い laws は、黙って無視しない
    let field = root.join("spec/field.yaml");
    let text = std::fs::read_to_string(&field).unwrap();
    std::fs::write(&field, text.replace("builtin/*", "builtin/AC-TETS")).unwrap();
    assert!(check().contains("builtin/AC-TETS"), "{}", check());
    std::fs::write(&field, text.replace("builtin/*", "builtin/AC-*")).unwrap();
    assert!(!check().contains("当たる法則がありません"));
}

// 解説の台本：無い・コミットしていない・git から外れているものを status が出す。済んだ工程の解説も、書き出した zip で聞ける。
#[test]
fn explain_scripts_are_tracked_and_kept_after_signoff() {
    let _l = lock();
    if !has("git") {
        eprintln!("git がありません");
        return;
    }
    let _e = EnvGuard::set(&[("CLAUDECODE", ""), ("CLAUDE_CODE_ENTRYPOINT", "")]);
    let td = tempdir();
    let root = td.path();
    let r = s(root);
    w(root, "spec/harness.yaml", "format: sdh/harness@1\n");
    w(root, "spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\nlaws: [builtin/*]\n");
    w(root, "spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
    git_init(root, "dev", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);
    let status = || sdh("", &["status", "--root", r]).1;
    let zip = root.join("out.zip");
    let export = || {
        let (code, out) = sdh("", &["explain", "--root", r, "--export", "--no-voice", "--out", s(&zip)]);
        assert_eq!(code, 0, "{out}");
        (out, String::from_utf8_lossy(&std::fs::read(&zip).unwrap()).into_owned())
    };
    // 次に確認する工程の台本だけを求める（始めていない工程は求めない）
    let out = status();
    assert!(out.contains("解説の台本を書く・書き直す必要があるもの") && out.contains("  field：まだ無い") && !out.contains("  strategy：まだ無い"), "{out}");
    // 審査が済んでも、台本が無ければ求め続ける。書き出しも注意を出す
    let (code, out) = sdh(&yes_with_reasons(), &["examine", "--root", r, "field"]);
    assert_eq!(code, 0, "{out}");
    let out = status();
    assert!(out.contains("  field：まだ無い") && out.contains("  strategy：まだ無い"), "{out}");
    let (out, z) = export();
    assert!(out.contains("[注意] 解説の台本") && out.contains("field（まだ無い）"), "{out}");
    assert!(!z.contains("/explain/field.html"));
    // 台本を書く
    let (_, t) = sdh("", &["explain", "--root", r, "--targets", "field"]);
    let fp = t.lines().find_map(|l| l.strip_prefix("fingerprint")).unwrap_or_else(|| panic!("{t}")).trim().to_string();
    w(root, ".sdh/explain/field.yaml", &format!("format: sdh/explain@1\nbundle: field\nfingerprint: {fp}\nvoices:\n  m: {{ name: 聞き手 }}\nsteps:\n  - {{ target: page-top, who: m, text: 結論から言います。 }}\n"));
    let (code, out) = sdh("", &["explain", "--root", r, "--check", "field"]);
    assert_eq!(code, 0, "{out}");
    let out = status();
    assert!(!out.contains("  field：まだ無い") && out.contains("  .sdh/explain/field.yaml：コミットしていない"), "{out}");
    // .gitignore で外れていても見つける
    w(root, ".gitignore", ".sdh/explain/\nout.zip\n");
    assert!(status().contains(".sdh/explain/field.yaml：.gitignore で git から外れている"), "{}", status());
    w(root, ".gitignore", "out.zip\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "script"]);
    assert!(!status().contains("git に入っていない解説の台本"), "{}", status());
    // 音声は git に入れない
    w(root, ".sdh/explain/audio/0123456789abcdef.wav", "x");
    assert!(!status().contains("git に入っている音声"));
    git(root, &["add", "-f", ".sdh/explain/audio/0123456789abcdef.wav"]);
    assert!(status().contains("git に入っている音声：1 件"), "{}", status());
    git(root, &["rm", "-q", "--cached", ".sdh/explain/audio/0123456789abcdef.wav"]);
    // 済んだ工程の解説が、別のページに入る
    let (out, z) = export();
    assert!(!out.contains("field（"), "{out}");
    assert!(z.contains("/explain/field.html"), "済んだ工程の解説のページがありません");
}

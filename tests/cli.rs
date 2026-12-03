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

    let (code, out) = sdh("y\n", &["examine", "--root", r, "field"]);
    assert_eq!(code, 0, "書いた本人の審査ができません: {out}");
    // 要チェック項目（sdh コマンドの規則が見つけた、人が決めること）は、審査・承認のときに示す
    assert!(out.contains("■ 要チェック項目"), "{out}");
    let (code, out) = sdh("y\n", &["examine", "--root", r, "strategy"]);
    assert_eq!(code, 0, "strategy の審査ができません: {out}");
    let (code, out) = sdh("y\n", &["approve", "--root", r, "field"]);
    assert!(code != 0 && out.contains("審査で確かめます"), "field を承認で受け付けました: {out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "examinations"]);
    let (code, out) = sdh("y\n", &["approve", "--root", r, "model"]);
    assert!(code != 0 && out.contains("書いた人以外"), "書いた本人が承認できてしまいました: {out}");
    git(root, &["config", "user.email", "reviewer@example.com"]);
    let (code, out) = sdh("y\n", &["approve", "--root", r, "model"]);
    assert_eq!(code, 0, "別の人が承認できません: {out}");
    assert!(out.contains("■ 中身"), "承認のときに中身を示していません: {out}");
    let (_, out) = sdh("", &["status", "--root", r]);
    assert!(out.contains("model") && !out.contains("失効"), "status が違います: {out}");

    // 視野を直すと、視野の審査が失効し、それを入力にした model の承認も失効する。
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
    // 関係もモデルもコードも無いコンテキスト。影響範囲をたどれない（sdh impact は「起点が…ありません」と返す）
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
    let (code, out) = sdh("y\n", &["approve", "--root", r, "change:CHG-0002"]);
    assert!(code == 0 && out.contains("受領証で検査していないこと") && out.contains("影響範囲に受入基準が無い"), "影響範囲に受入基準が無い変更要求を承認できません: {out}");
    // affects の要素から何もたどれない変更要求も、これまでどおり承認できる。受領証で検査していないことを示す
    let (code, out) = sdh("y\n", &["approve", "--root", r, "change:CHG-0003"]);
    assert!(code == 0 && out.contains("影響範囲をたどれない"), "影響範囲をたどれない変更要求を承認できません: {out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "approval"]);

    // 受領証が無ければ、承認できない
    let (code, out) = sdh("y\n", &["approve", "--root", r, "change:CHG-0001"]);
    assert!(code != 0 && out.contains("受領証が無い"), "受領証が無いのに承認できました: {out}");
    assert!(!root.join("spec/approvals/change-CHG-0001.yaml").exists(), "受領証が無いのに記録しました");

    // 影響範囲に入る受入基準が落ちていれば、承認できない
    let (_, out) = sdh("", &["attest", "--root", r, "--", "sh", "-c", "cat fail.txt"]);
    assert!(out.contains("fail 1"), "受領証が違います: {out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "receipt"]);
    let (code, out) = sdh("y\n", &["approve", "--root", r, "change:CHG-0001"]);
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
    let (code, out) = sdh("y\n", &["approve", "--root", r, "change:CHG-0001"]);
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
    let (code, out) = sdh("y\n", &["approve", "--root", r, "change:CHG-0001"]);
    assert!(code != 0 && out.contains("コミットしていない変更がある状態で作られています"), "dirty の受領証で承認できました: {out}");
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
    sdh("y\n", &["examine", "--root", r, "field"]);
    sdh("y\n", &["examine", "--root", r, "strategy"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "examinations"]);
    git(root, &["config", "user.email", "rev@example.com"]);
    let (code, out) = sdh("y\n", &["approve", "--root", r, "model"]);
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
    w(root, "test/a_test.go", "package a\n\n// AC-0001-01\nfunc TestA(t *testing.T) {}\n"); // 視野（src/**）の外
    git_init(root, "x", "dev@example.com");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "spec"]);
    let (_, out) = sdh("", &["check", "--root", r]);
    assert!(!out.contains("AC-TEST"), "書く途中の機能仕様で AC-TEST が出ました: {out}");
    sdh("y\n", &["examine", "--root", r, "field"]);
    sdh("y\n", &["examine", "--root", r, "strategy"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "examinations"]);
    git(root, &["config", "user.email", "rev@example.com"]);
    sdh("y\n", &["approve", "--root", r, "model"]);
    let (code, out) = sdh("y\n", &["approve", "--root", r, "feature:FEAT-0001"]);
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

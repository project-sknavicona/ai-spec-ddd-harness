//! FEAT-0024-COMPAT の受入テスト：0.9.19 の実行ファイルの出力の記録と、新しい実行ファイルの出力を比べる。
//!
//! 記録は conformance/testdata/baseline/ にあり、scripts/record-baseline.py が作る（書き方もそこに書いてある）。
//! 比べるコマンドの一覧は、記録とは別に、ここでも適合テストの入力から求める。記録に欠けや余りがあれば失敗する。
//!
//! 比較の仕組みが正しいことは、0.9.19 の実行ファイルに差し替えて、同じ確認がすべて通ることで確かめる。
//!   SDH_0_9_19=<sdh-x86_64-unknown-linux-musl のパス> cargo test --test acceptance feat_0024_baseline -- --ignored
//! 差し替わるのは、ふだんは動かない（#[ignore]）with_0_9_19 の中だけで、SHA-256 が 0.9.19 のものでなければ失敗する。
//! ほかのテストは環境変数を見ずに、いつもビルドした sdh を起動する。
//!
//! 人の端末でしかできないコマンドは、使い方の表示（引数なしと -h）のほかは起動しない。標準入力はいつも空のパイプにし、
//! Claude Code の環境変数も外さないので、人の端末の確認は通らない。
//! sdh check・sdh hook stop・書いた本人の審査が、同じエラー（法則・先頭の位置・メッセージ）を示すことは、
//! feat_0024_command.rs の ac_0024_36_same_result が、人の端末の確認を差し替えて確かめる。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use regex::Regex;
use sha2::{Digest, Sha256};

use crate::support::since_baseline;

// ---- 実行ファイル ----

/// 確かめる対象の実行ファイル。
struct Exe {
    path: PathBuf,
    version: String,
}

/// ビルドした sdh。
fn built() -> Exe {
    Exe { path: env!("CARGO_BIN_EXE_sdh").into(), version: env!("CARGO_PKG_VERSION").into() }
}

/// 1 回の実行の結果。
#[derive(PartialEq, Debug)]
struct Run {
    code: i32,
    out: String,
    err: String,
}

impl Exe {
    fn is_baseline(&self) -> bool {
        self.version == "0.9.19"
    }

    /// 結果に関わる環境変数を除き、git の利用者の設定を読ませないコマンド。
    fn command(&self, cwd: &Path, args: &[&str]) -> Command {
        let mut c = clean(Command::new(&self.path));
        c.current_dir(cwd).args(args);
        c
    }

    fn run(&self, cwd: &Path, args: &[&str]) -> Run {
        finish(self.command(cwd, args).stdin(Stdio::piped()))
    }
}

fn clean(mut c: Command) -> Command {
    for (k, _) in std::env::vars_os() {
        let name = k.to_string_lossy();
        if ["GIT_", "GITHUB_", "SDH_", "VOICEVOX"].iter().any(|p| name.starts_with(p)) {
            c.env_remove(&k);
        }
    }
    // 無いファイルを指すと、git は利用者の設定を読まない
    c.env("GIT_CONFIG_GLOBAL", std::env::temp_dir().join("sdh-no-gitconfig")).env("GIT_CONFIG_NOSYSTEM", "1");
    c
}

fn finish(c: &mut Command) -> Run {
    let o = c.output().unwrap_or_else(|e| panic!("{c:?} を起動できません: {e}"));
    let text = |b: Vec<u8>| String::from_utf8(b).expect("UTF-8 の出力");
    Run { code: o.status.code().unwrap_or(-1), out: text(o.stdout), err: text(o.stderr) }
}

fn git(root: &Path, args: &[&str]) -> String {
    let mut c = clean(Command::new("git"));
    let r = finish(c.current_dir(root).args(["-c", "core.autocrlf=false"]).args(args));
    assert_eq!(r.code, 0, "git {args:?}: {}", r.err);
    r.out
}

// ---- 一時フォルダーとファイル ----

/// 終わったら消す一時フォルダー。
struct Temp(PathBuf);

impl Temp {
    fn new() -> Temp {
        static N: AtomicUsize = AtomicUsize::new(0);
        // macOS の一時フォルダーは別名（シンボリックリンク）なので、本当のパスにする
        let base = if cfg!(windows) { std::env::temp_dir() } else { std::env::temp_dir().canonicalize().unwrap() };
        let p = base.join(format!("sdh-baseline-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&p).unwrap();
        Temp(p)
    }

    /// 適合テストの入力などを、git のリポジトリでない場所にコピーする。
    fn copy_of(src: &Path) -> Temp {
        let t = Temp::new();
        for rel in files_under(src) {
            let to = t.0.join(&rel);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(src.join(&rel), to).unwrap();
        }
        t
    }

    fn str(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{} を読めません: {e}", p.display()))
}

/// フォルダーの下のファイルを、/ 区切りの相対パスの順に返す（.git の中は除く）。
fn files_under(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{} を読めません: {e}", dir.display())) {
            let e = e.unwrap();
            let rel = format!("{prefix}{}", e.file_name().to_str().unwrap());
            if !e.path().is_dir() {
                out.push(rel);
            } else if rel != ".git" {
                walk(&e.path(), &format!("{rel}/"), out);
            }
        }
    }
    let mut out = vec![];
    walk(dir, "", &mut out);
    out.sort();
    out
}

fn contents(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    files_under(dir).into_iter().map(|f| (f.clone(), std::fs::read(dir.join(f)).unwrap())).collect()
}

fn edit(root: &Path, rel: &str, from: &str, to: &str) {
    let text = read(&root.join(rel));
    assert!(text.contains(from), "{rel} に {from} がありません");
    std::fs::write(root.join(rel), text.replacen(from, to, 1)).unwrap();
}

// ---- 比べるコマンドの一覧（詳細の「比較するコマンド」） ----

/// 適合テストの例のフォルダー。
fn cases() -> Vec<(String, PathBuf)> {
    let dir = repo("conformance/testdata/cases");
    let names: BTreeSet<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.into_iter().map(|n| (n.clone(), dir.join(n))).filter(|(_, p)| p.is_dir()).collect()
}

/// 0.9.19 の時点の 25 の例（後から足した例は、記録と比べない）。
fn recorded_cases() -> Vec<(String, PathBuf)> {
    let list = read(&repo("conformance/testdata/baseline.txt"));
    cases().into_iter().filter(|(n, _)| list.contains(&format!("/cases/{n}/"))).collect()
}

/// 例の today（受容の期限を比べる日付）。
fn today(case: &Path) -> Option<String> {
    std::fs::read_to_string(case.join("today")).ok().map(|t| t.trim().to_string())
}

fn captures(re: &str, text: &str) -> BTreeSet<String> {
    Regex::new(re).unwrap().captures_iter(text).map(|c| c[1].trim().to_string()).collect()
}

/// 引数なしで実行すると、使い方を出して終わるコマンド。
const NO_ARGS: &str = "new why contract impact external visual hook ci attest panel review resolve accept examine approve restart";
/// オプションを読むコマンド（-h を付けて実行する）。
const HELP: &[&str] = &[
    "init", "new story", "new feature", "new flow", "new change", "new observation", "new adr", "story", "story list", "story tree", "why", "contract",
    "check", "observe", "visual verify", "visual plan", "impact", "external list", "status", "explain", "examine", "approve", "delegate", "panel", "demo",
    "wording", "review", "resolve", "accept", "restart", "undo", "attest", "recheck", "ci signoffs", "migrate",
];
const SCAFFOLD: &[&str] =
    &["init", "new story", "new feature", "new flow", "new observation", "new change --affects main --source OBS-0001", "new adr"];

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(String::from).collect()
}

fn case_commands(case: &Path) -> Vec<Vec<String>> {
    let input = case.join("input");
    let spec: String = files_under(&input)
        .iter()
        .filter(|f| f.starts_with("spec/") && f.ends_with(".yaml"))
        .map(|f| String::from_utf8_lossy(&std::fs::read(input.join(f)).unwrap()).into_owned() + "\n")
        .collect();
    let ids = captures(r#"(?m)^\s*(?:- )?(?:\{\s*)?id:\s*"?((?:REL|FLOW|FEAT|CHG)-[^\s",}]+)"#, &spec);
    let mut refs = captures(r#"\{\s*kind:[^}\n]*?\bref:\s*"?([^,}"\n]+)"#, &spec);
    refs.insert("個人情報保護法".into());
    let laws = captures(r#""law": "([^"]+)""#, &read(&case.join("expected.json")));

    let mut out = vec![];
    let mut add = |line: &str, rest: &[&str]| {
        let mut c = words(line);
        c.extend(["--root", "<ROOT>"].iter().chain(rest).map(|x| x.to_string()));
        out.push(c);
    };
    let date = today(case).map(|t| format!(" --today {t}")).unwrap_or_default();
    for f in ["text", "json", "sarif"] {
        add(&format!("check --format {f}{date}"), &[]);
    }
    for l in &laws {
        add(&format!("why --law {l}"), &[]);
    }
    for f in ["text", "json"] {
        ids.iter().for_each(|id| add(&format!("impact --format {f}"), &[id]));
        refs.iter().for_each(|r| add(&format!("impact --format {f}"), &["--basis", r]));
        files_under(&input).iter().filter(|p| p.starts_with("src/")).for_each(|p| add(&format!("contract --format {f}"), &[p]));
        for c in ["external list", "visual verify", "visual plan"] {
            add(&format!("{c} --format {f}"), &[]);
        }
    }
    for c in ["observe", "story", "story tree", "story tree --format mermaid", "migrate --dry-run", "status", "wording", "wording --list", "demo --check --no-voice"] {
        add(c, &[]);
    }
    out
}

fn rooted(lines: &[&str]) -> Vec<Vec<String>> {
    lines.iter().map(|l| words(&format!("{l} --root <ROOT>"))).collect()
}

fn usage_commands() -> Vec<Vec<String>> {
    let help = HELP.iter().map(|c| words(&format!("{c} -h")));
    ["help", "version"].into_iter().chain(NO_ARGS.split(' ')).map(words).chain(help).collect()
}

fn project_commands() -> Vec<Vec<String>> {
    rooted(&["status", "check --format json"])
}

fn changed_commands() -> Vec<Vec<String>> {
    rooted(&["status", "check --base HEAD --format text", "check --base HEAD --format json", "check --new-only --format text", "check --new-only --format json"])
}

fn demo_commands() -> Vec<Vec<String>> {
    rooted(&["demo --check --no-voice"])
}

// ---- 記録と、比較 ----

/// 記録の書き方での、コマンドの見出し。
fn title(args: &[String]) -> String {
    let shown: Vec<String> = args.iter().map(|a| if a.contains(' ') { format!("'{a}'") } else { a.clone() }).collect();
    format!("$ sdh {}", shown.join(" "))
}

/// 記録のファイルを読み、見出しごとの行（終了コード・標準出力・標準エラー）にする。
fn blocks(text: &str) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut key = String::new();
    for l in text.lines().filter(|l| !l.is_empty()) {
        if l.starts_with("$ ") || l.starts_with("file: ") {
            key = l.to_string();
            assert!(out.insert(key.clone(), vec![]).is_none(), "記録に同じ見出しが 2 つあります: {l}");
        } else {
            out.get_mut(&key).expect("見出しの無い行").push(l.to_string());
        }
    }
    out
}

fn recorded(target: &str) -> BTreeMap<String, Vec<String>> {
    let load = |t: &str| blocks(&read(&repo(&format!("conformance/testdata/baseline/outputs/{t}.txt"))));
    let mut m = load(target);
    for (k, v) in m.iter_mut() {
        if let Some(t) = v.first().and_then(|l| l.strip_prefix("same: ")) {
            *v = load(t).remove(k).unwrap_or_else(|| panic!("{t} の記録に「{k}」がありません"));
        }
    }
    m
}

/// 出力を、記録と同じ書き方の行にする。
fn marked(mark: char, text: &str) -> Vec<String> {
    if text.is_empty() {
        return vec![];
    }
    let mut v: Vec<String> = text.strip_suffix('\n').unwrap_or(text).split('\n').map(|l| format!("{mark}|{l}")).collect();
    if !text.ends_with('\n') {
        v.push(format!("{mark}\\"));
    }
    v
}

/// 詳細の「置き換え」の表のとおりに置き換える。
fn normalize(text: &str, root: &str, version: &str) -> String {
    let v = regex::escape(version);
    let text = text.replace(root, "<ROOT>").replace(&root.replace('\\', "/"), "<ROOT>");
    let text = Regex::new(&format!(r"(\bsdh |[a-z]@|コマンド（){v}([^0-9.]|$)")).unwrap().replace_all(&text, "${1}<VERSION>${2}").into_owned();
    Regex::new(&format!(r#"("name": "sdh",\s*"version": "){v}""#)).unwrap().replace_all(&text, "${1}<VERSION>\"").into_owned()
}

fn result_lines(exe: &Exe, root: &Temp, r: &Run) -> Vec<String> {
    let n = |t: &str| normalize(t, root.str(), &exe.version);
    let mut v = vec![format!("exit: {}", r.code)];
    v.extend(marked('1', &n(&r.out)));
    v.extend(marked('2', &n(&r.err)));
    v
}

/// 最初に違う行を、どの出力の何行目かと一緒に返す。
fn difference(want: &[String], got: &[String]) -> Option<String> {
    let i = (0..want.len().max(got.len())).find(|&i| want.get(i) != got.get(i))?;
    let line = want.get(i).or(got.get(i)).unwrap();
    let mark = line.chars().next().unwrap();
    let side = if want.get(i).is_some() { want } else { got };
    let no = side[..=i].iter().filter(|l| l.starts_with(mark)).count();
    let place = match mark {
        '1' => format!("標準出力の {no} 行目"),
        '2' => format!("標準エラーの {no} 行目"),
        'f' => format!("{no} 行目"),
        _ => "終了コード".into(),
    };
    let show = |x: Option<&String>| x.map_or("（行が無い）".to_string(), |l| l.clone());
    Some(format!("{place}\n    記録: {}\n    今回: {}", show(want.get(i)), show(got.get(i))))
}

/// 0.9.19 の記録を、その後に変えた出力に直す（詳細の「置き換え」）。
fn with_changes(target: &str, title: &str, record: &[String]) -> Vec<String> {
    let record: Vec<String> = record.iter().map(|line| since_baseline::form(line)).collect();
    let record = since_baseline::usage(title, record);
    if title == "$ sdh new" {
        // 種類の一覧に id を加えた
        return record.iter().map(|line| line.replace("|adr [", "|adr|id [")).collect();
    }
    let format = |name: &str| title.contains(&format!("--format {name}"));
    let change: fn(&str, &str) -> String = match title.strip_prefix("$ sdh ") {
        Some(c) if c.starts_with("check ") && format("json") => since_baseline::json,
        Some(c) if c.starts_with("check ") && format("text") => since_baseline::text,
        Some(c) if c.starts_with("check ") && format("sarif") => since_baseline::sarif,
        _ => return record,
    };
    let (out, rest): (Vec<&String>, Vec<&String>) = record.iter().partition(|l| l.starts_with("1|"));
    let text: String = out.iter().map(|l| format!("{}\n", &l[2..])).collect();
    let mut lines = vec![rest[0].clone()];
    lines.extend(marked('1', &change(target, &text)));
    lines.extend(rest[1..].iter().map(|l| l.to_string()));
    lines
}

/// 違いを集める。コマンドの数も数える。
#[derive(Default)]
struct Differences {
    compared: usize,
    found: Vec<String>,
}

impl Differences {
    fn compare(&mut self, exe: &Exe, target: &str, root: &Temp, commands: &[Vec<String>]) {
        let record = recorded(target);
        for c in commands {
            let args: Vec<String> = c.iter().map(|a| a.replace("<ROOT>", root.str())).collect();
            let r = exe.run(&root.0, &args.iter().map(String::as_str).collect::<Vec<_>>());
            self.compared += 1;
            let want = record.get(&title(c)).unwrap_or_else(|| panic!("{target} の記録に「{}」がありません", title(c)));
            let want = if exe.is_baseline() { want.clone() } else { with_changes(target, &title(c), want) };
            let mut got = result_lines(exe, root, &r);
            if title(c) == "$ sdh help" {
                got.retain(|l| ["env", "complete", "merge-records", "accept --risk", "accept --list", "accept --remove"].iter().all(|name| !l.starts_with(&format!("1|  {name} "))));
            }
            if let Some(d) = difference(&want, &got) {
                self.found.push(format!("[{target}] {}\n  {d}", title(c)));
            }
        }
    }

    fn finish(self) {
        println!("実際: 比べたコマンドかファイル={}", self.compared);
        println!("実際: 違いの件数={}", self.found.len());
        let shown = self.found.iter().take(20).cloned().collect::<Vec<_>>().join("\n");
        assert!(self.found.is_empty(), "0.9.19 の記録と違うものが {} 件あります（20 件まで表示）\n{shown}", self.found.len());
    }
}

/// 0.9.19 で記録した案件を、bundle から取り出す。
fn recorded_project() -> Temp {
    let t = Temp::new();
    let bundle = repo("conformance/testdata/baseline/project.bundle");
    git(&t.0, &["init", "-q", "-b", "main"]);
    git(&t.0, &["config", "user.email", "dev@example.com"]);
    git(&t.0, &["config", "core.autocrlf", "false"]);
    git(&t.0, &["fetch", "-q", bundle.to_str().unwrap(), "main"]);
    git(&t.0, &["reset", "-q", "--hard", "FETCH_HEAD"]);
    t
}

fn check_case(exe: &Exe, case: &Path, root: &Temp, no_git: bool) -> Run {
    let date = today(case);
    let mut args = vec!["check", "--format", "json", "--root", root.str()];
    if let Some(d) = &date {
        args.extend(["--today", d]);
    }
    let mut c = exe.command(&root.0, &args);
    if no_git {
        c.env("PATH", root.0.join("no-such-dir"));
    }
    finish(c.stdin(Stdio::piped()))
}

fn sha256(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// 詳細に書いた、0.9.19 のリリースの実行ファイルの SHA-256。
fn released_sha256() -> String {
    let found = captures(r"SHA-256 は `([0-9a-f]{64})`", &read(&repo("spec/detail/FEAT-0024-COMPAT.md")));
    assert_eq!(found.len(), 1, "詳細に SHA-256 が 1 つ書かれていません");
    found.into_iter().next().unwrap()
}

// ---- 受入基準ごとの確認（実行ファイルを受け取る） ----

fn exit_codes(exe: &Exe) {
    let pass = Temp::new();
    let boundary = Temp::new();
    for t in [&pass, &boundary] {
        assert_eq!(exe.run(&t.0, &["init", "--root", t.str()]).code, 0, "sdh init ができません");
    }
    edit(&pass.0, "spec/field.yaml", "laws: [builtin/*, project/*]", "laws: [SPEC-ID]");
    let fail = Temp::copy_of(&repo("conformance/testdata/cases/02-schema/input"));
    for (name, t, code) in [("pass", &pass, 0), ("pass_with_boundary", &boundary, 0), ("fail", &fail, 1)] {
        let with = exe.run(&std::env::temp_dir(), &["check", "--root", t.str()]);
        let without = exe.run(&t.0, &["check"]);
        println!("実際: {name} の終了コード={}・{}", with.code, without.code);
        println!("実際: {name} の 1 行目={:?}", with.out.lines().next());
        assert!(with.out.lines().next().is_some_and(|l| l.contains(&format!("（{name}）"))), "{}{}", with.out, with.err);
        assert_eq!((with.code, without.code), (code, code));
        assert_eq!(with.out, without.out, "--root の有無で標準出力が違います");
    }
}

fn cases_match(exe: &Exe) {
    let (all, mut failed) = (cases(), vec![]);
    for (name, case) in &all {
        let r = check_case(exe, case, &Temp::copy_of(&case.join("input")), false);
        let want = read(&case.join("expected.json")).replace("\r\n", "\n");
        let want = if exe.is_baseline() { want } else { since_baseline::json(name, &want) };
        if let Some(d) = difference(&marked('1', &want), &marked('1', &r.out)) {
            failed.push(format!("[{name}] {d}"));
        }
    }
    println!("実際: 例の数={} 一致しない例の数={}", all.len(), failed.len());
    assert!(all.len() >= 25);
    assert!(failed.is_empty(), "期待値と違います\n{}", failed.join("\n"));
}

fn repeats(exe: &Exe) {
    let all = recorded_cases();
    let mut changed = vec![];
    for (name, case) in &all {
        let root = Temp::copy_of(&case.join("input"));
        let first = check_case(exe, case, &root, false).out;
        assert!(!first.is_empty(), "{name}: 標準出力が空です");
        if (1..5).any(|_| check_case(exe, case, &root, false).out != first) {
            changed.push(name);
        }
    }
    println!("実際: 例の数={} 実行ごとに変わる例={changed:?}", all.len());
    assert_eq!(all.len(), 25);
    assert!(changed.is_empty());
}

fn outputs(exe: &Exe) {
    let mut d = Differences::default();
    for (name, case) in recorded_cases() {
        d.compare(exe, &name, &Temp::copy_of(&case.join("input")), &case_commands(&case));
    }
    d.compare(exe, "demo", &Temp::copy_of(&repo("conformance/testdata/baseline/demo")), &demo_commands());
    d.compare(exe, "usage", &Temp::new(), &usage_commands());
    let project = changed_project();
    d.compare(exe, "project-changed", &project, &changed_commands());
    d.finish();
}

fn changed_project() -> Temp {
    let t = recorded_project();
    edit(&t.0, "spec/contexts/main/model.yaml", "\n", " # x\n");
    t
}

fn scaffold(exe: &Exe) {
    let root = Temp::new();
    let mut want = blocks(&read(&repo("conformance/testdata/baseline/files.txt")));
    let mut d = Differences::default();
    let date = Regex::new(r"(?m)^- 日付：\d{4}-\d{2}-\d{2}$").unwrap();
    let mut got: Vec<(String, Vec<String>)> = vec![];
    // 新しい番号は時刻で決まるので、0.9.19 が付けた 0001 に直して比べる
    let number = Regex::new(r"\b(STORY|FEAT|FLOW|OBS|CHG|ADR|REQ|AC)-[0-9][0-9A-HJKMNP-TV-Z]{7}\b").unwrap();
    let with_first_number = |text: &str| if exe.is_baseline() { text.to_string() } else { number.replace_all(text, "${1}-0001").into_owned() };
    for line in SCAFFOLD {
        // 0.9.19 の観測記録は OBS-0001 になるので、今の版でも、作った観測記録の ID を出典にする
        let observation = files_under(&root.0).into_iter().find_map(|f| Some(f.strip_prefix("spec/observations/")?.strip_suffix(".yaml")?.to_string()));
        let args = words(&line.replace("OBS-0001", observation.as_deref().unwrap_or("OBS-0001")));
        let r = exe.run(&root.0, &args.iter().map(String::as_str).collect::<Vec<_>>());
        got.push((title(&words(line)), result_lines(exe, &root, &r).iter().map(|l| with_first_number(l)).collect()));
    }
    for f in files_under(&root.0) {
        let text = with_first_number(&read(&root.0.join(&f)));
        got.push((format!("file: {}", with_first_number(&f)), marked('f', &date.replace_all(&text, "- 日付：<TIME>"))));
    }
    println!("実際: できたファイル={:?}", files_under(&root.0));
    for (key, lines) in got {
        d.compared += 1;
        match want.remove(&key) {
            None => d.found.push(format!("記録に無いもの：{key}")),
            Some(w) => d.found.extend(difference(&w, &lines).map(|x| format!("{key}\n  {x}"))),
        }
    }
    d.found.extend(want.keys().map(|k| format!("できなかったもの：{k}")));
    d.finish();
}

fn old_records_stay_valid(exe: &Exe) {
    let t = recorded_project();
    let before = contents(&t.0);
    let status = exe.run(&t.0, &["status"]).out;
    let marks: Vec<&str> = status.lines().take_while(|l| !l.is_empty()).collect();
    println!("実際: 工程成果物の状態={marks:#?}");
    assert_eq!(marks.len(), 6, "{status}");
    assert!(marks.iter().all(|l| l.contains("：有効")), "{status}");
    let mut d = Differences::default();
    d.compare(exe, "project", &t, &project_commands());
    d.finish();
    let dirty = git(&t.0, &["status", "--porcelain", "--ignored"]);
    println!("実際: 変わったファイル={dirty:?}");
    assert!(dirty.is_empty() && contents(&t.0) == before, "リポジトリのファイルが変わりました: {dirty}");
}

fn changed_model_goes_stale(exe: &Exe) {
    let t = changed_project();
    let status = exe.run(&t.0, &["status"]).out;
    for (bundle, label) in [("field", "有効"), ("strategy", "有効"), ("model", "失効"), ("feature", "失効"), ("verify", "失効")] {
        let line = status.lines().find(|l| l.starts_with(&format!("{bundle} "))).unwrap_or_default();
        println!("実際: {bundle}={line}");
        assert!(line.contains(&format!("：{label}")), "{bundle} が{label}ではありません: {status}");
    }
    let mut d = Differences::default();
    d.compare(exe, "project-changed", &t, &changed_commands()[..1]);
    d.finish();
}

fn works_without_git(exe: &Exe) {
    let all = recorded_cases();
    let mut changed = vec![];
    for (name, case) in &all {
        let root = Temp::copy_of(&case.join("input"));
        let (with, without) = (check_case(exe, case, &root, false), check_case(exe, case, &root, true));
        assert!(!with.out.is_empty(), "{name}: 標準出力が空です");
        if (&with.out, with.code) != (&without.out, without.code) {
            changed.push(name);
        }
    }
    println!("実際: 例の数={} git の有無で変わる例={changed:?}", all.len());
    assert_eq!(all.len(), 25);
    assert!(changed.is_empty());
}

fn int_defaults(exe: &Exe) {
    let t = Temp::new();
    // オプションの行と、その次の説明の行
    let option = |cmd: &str, head: &str| {
        let r = exe.run(&t.0, &[cmd, "-h"]);
        let ls: Vec<&str> = r.err.lines().collect();
        let i = ls.iter().position(|l| *l == head).unwrap_or_else(|| panic!("sdh {cmd} -h に {head:?} がありません: {}", r.err));
        println!("実際: sdh {cmd} -h の {head:?} の説明={:?}", ls.get(i + 1));
        ls.get(i + 1).unwrap_or(&"").to_string()
    };
    assert!(!option("story", "  -depth int").contains("(default"));
    assert!(!option("check", "  -base string").contains("(default"));
    assert!(option("recheck", "  -n int").ends_with(" (default 10)"));
    option("attest", "  -junit value");
}

// ---- テスト ----

#[test]
fn ac_0024_17_exit_codes() {
    exit_codes(&built());
}

#[test]
fn ac_0024_18_cases_match_expected() {
    cases_match(&built());
}

#[test]
fn ac_0024_19_cases_are_unchanged() {
    let list = read(&repo("conformance/testdata/baseline.txt"));
    let mut bad = vec![];
    for l in list.lines() {
        let (blob, path) = l.split_once("  ").expect("「ブロブ ID  パス」の行");
        let now = std::fs::read(repo(path)).map(|b| {
            let mut h = sha1_smol::Sha1::new();
            h.update(format!("blob {}\0", b.len()).as_bytes());
            h.update(&b);
            h.digest().to_string()
        });
        match now {
            Ok(id) if id == blob => {}
            Ok(id) => bad.push(format!("{path}: 変わりました（{blob} → {id}）")),
            Err(e) => bad.push(format!("{path}: {e}")),
        }
    }
    println!("実際: 一覧のファイルの数={} 変わったか消えたもの={bad:?}", list.lines().count());
    assert_eq!(recorded_cases().len(), 25, "一覧の例が 25 ではありません");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn ac_0024_20_same_output_every_time() {
    repeats(&built());
}

#[test]
fn ac_0024_21_outputs_match_baseline() {
    outputs(&built());
}

#[test]
fn ac_0024_22_scaffold_files_match_baseline() {
    scaffold(&built());
}

#[test]
fn ac_0024_23_baseline_is_complete() {
    let source = read(&repo("conformance/testdata/baseline/source.txt"));
    println!("実際: 記録に使った実行ファイル={source}");
    assert!(source.lines().any(|l| l == "version: 0.9.19"));
    assert!(source.lines().any(|l| l == format!("sha256: {}", released_sha256())));

    let mut want: Vec<(String, Vec<Vec<String>>)> = recorded_cases().into_iter().map(|(n, p)| (n, case_commands(&p))).collect();
    want.push(("demo".into(), demo_commands()));
    want.push(("usage".into(), usage_commands()));
    want.push(("project".into(), project_commands()));
    want.push(("project-changed".into(), changed_commands()));
    let (mut count, mut bad) = (0, vec![]);
    for (target, commands) in &want {
        let titles: BTreeSet<String> = commands.iter().map(|c| title(c)).collect();
        let record: BTreeSet<String> = recorded(target).into_iter().filter(|(_, v)| v.first().is_some_and(|l| l.starts_with("exit: "))).map(|x| x.0).collect();
        count += titles.len();
        bad.extend(titles.symmetric_difference(&record).map(|t| format!("[{target}] {t}")));
    }
    println!("実際: 対象の数={} コマンドの数={count} 記録の欠けか余り={bad:?}", want.len());
    let files: BTreeSet<String> = files_under(&repo("conformance/testdata/baseline/outputs")).into_iter().collect();
    assert_eq!(files, want.iter().map(|(t, _)| format!("{t}.txt")).collect(), "記録のファイルの一覧が違います");
    assert!(bad.is_empty(), "記録に欠けているか、余っているコマンドがあります\n{}", bad.join("\n"));
}

#[test]
fn ac_0024_24_old_records_stay_valid() {
    old_records_stay_valid(&built());
}

#[test]
fn ac_0024_25_changed_model_goes_stale() {
    changed_model_goes_stale(&built());
}

#[test]
fn ac_0024_26_works_without_git() {
    works_without_git(&built());
}

#[test]
fn ac_0024_38_defaults_in_help() {
    int_defaults(&built());
}

/// 比較の仕組みの確認：0.9.19 の実行ファイルで、上の確認がすべて通る（先頭のコメント）。
#[cfg(unix)]
#[test]
#[ignore = "0.9.19 の実行ファイルのパスを SDH_0_9_19 で渡して実行する"]
fn with_0_9_19() {
    let path = PathBuf::from(std::env::var_os("SDH_0_9_19").expect("SDH_0_9_19 に 0.9.19 の実行ファイルのパスを渡してください"));
    assert_eq!(sha256(&std::fs::read(&path).unwrap()), released_sha256(), "0.9.19 の実行ファイルではありません");
    let old = Exe { path, version: "0.9.19".into() };
    exit_codes(&old);
    cases_match(&old);
    repeats(&old);
    outputs(&old);
    scaffold(&old);
    old_records_stay_valid(&old);
    changed_model_goes_stale(&old);
    works_without_git(&old);
    int_defaults(&old);
}

/// 比較の仕組みの確認：1 文字の違いと、行の過不足を、場所と一緒に見つける。
#[test]
fn differences_are_located() {
    let r = |out: &str, err: &str| {
        let mut v = vec!["exit: 0".to_string()];
        v.extend(marked('1', out));
        v.extend(marked('2', err));
        v
    };
    let want = r("a\nb\n", "e\n");
    assert_eq!(difference(&want, &want), None);
    for (got, place) in [
        (r("a\nB\n", "e\n"), "標準出力の 2 行目"),
        (r("a\nb", "e\n"), "標準エラーの 1 行目"),
        (r("a\nb\n", ""), "標準エラーの 1 行目"),
        (r("a\nb\n", "e\nf\n"), "標準エラーの 2 行目"),
    ] {
        let d = difference(&want, &got).unwrap_or_default();
        println!("実際: 違いの場所={d}");
        assert!(d.starts_with(place), "{d}");
    }
    // バージョンは、決めた所だけを置き換える
    let n = normalize("sdh 1.2.3 x@1.2.3\" /t/a 1.2.3 sdh 1.2.34", "/t", "1.2.3");
    assert_eq!(n, "sdh <VERSION> x@<VERSION>\" <ROOT>/a 1.2.3 sdh 1.2.34");
}

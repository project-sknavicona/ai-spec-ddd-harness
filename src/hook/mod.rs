//! Claude Code のフックの判定を行う（05 の「フック」）。
//! フックが止めるのは善意の AI のうっかりで、意図的な回避は CI とリポジトリの保護で止める。

mod log;
mod shell;

pub use log::*;
pub use shell::*;

use std::path::Path;
use std::time::SystemTime;

use crate::gojson::Value;
use crate::signoff::{self, ACCEPTANCES_PATH};
use crate::telescope::{self, Scope};
use crate::util::{base, join, walk_files};
use crate::visual;

/// Claude Code がフックに標準入力で渡す JSON のうち、判定に使う部分。
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    /// hook_event_name
    pub event: String,
    pub tool_name: String,
    /// tool_input（オブジェクト）
    pub tool_input: Value,
    pub cwd: String,
    /// 作業の終了時のフックで戻した後の、2 回目の呼び出しか（Claude Code が渡す）。
    pub stop_hook_active: bool,
    /// session_id（同じセッションに、同じ約束を何度も渡さないために使う）
    pub session_id: String,
}

impl Default for Input {
    fn default() -> Self {
        Input { event: String::new(), tool_name: String::new(), tool_input: Value::Null, cwd: String::new(), stop_hook_active: false, session_id: String::new() }
    }
}

/// Go の json の項目の引き方（大文字と小文字を区別しない一致も受け付け、後に書いたものが勝つ）。
fn get<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    match v {
        Value::Obj(kv) => kv.iter().rev().find(|(k, _)| k == name || k.eq_ignore_ascii_case(name)).map(|(_, v)| v),
        _ => None,
    }
}

impl Input {
    /// JSON の値から読む。形の違う項目は空として扱う。
    pub fn from_value(v: &Value) -> Input {
        let s = |k: &str| get(v, k).and_then(Value::as_str).unwrap_or("").to_string();
        Input {
            event: s("hook_event_name"),
            tool_name: s("tool_name"),
            tool_input: get(v, "tool_input").cloned().unwrap_or(Value::Null),
            cwd: s("cwd"),
            stop_hook_active: matches!(get(v, "stop_hook_active"), Some(Value::Bool(true))),
            session_id: s("session_id"),
        }
    }

    /// tool_input の文字列の項目（無いか文字列でなければ空）。
    fn input_str(&self, key: &str) -> String {
        self.tool_input.get(key).and_then(Value::as_str).unwrap_or("").to_string()
    }
}

/// 判定。deny が空なら許可。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decision {
    pub deny: String,
    /// 許可するときに AI に渡す文脈（ファイルごとの約束。sdh contract）。空なら渡さない。
    pub context: String,
}

fn deny(s: String) -> Decision {
    Decision { deny: s, context: String::new() }
}

/// フックで渡す約束の、文字数の上限（Claude Code が渡せる文脈の上限 10,000 文字より小さくする）。
const CONTRACT_MAX_CHARS: usize = 6000;

/// 同じセッションに渡した約束の記録の置き場所（根からの相対パス。リポジトリには含めない）。
const CONTRACT_SEEN_DIR: &str = ".sdh/log/contract";

/// AI が書き換えてはならない場所（sdh コマンドだけが書く記録）。
const PROTECTED: &[&str] = &[
    "spec/examinations/",
    "spec/approvals/",
    "spec/reviews/",
    "spec/resolutions/",
    ACCEPTANCES_PATH,
    signoff::RESTARTS_PATH,
    signoff::DELEGATIONS_PATH,
    "spec/panels/",
    ".sdh/attest/",
];

/// AI のセッションから実行してはならない sdh のコマンド。
const HUMAN_ONLY: &[&str] = &["examine", "approve", "accept", "restart", "undo", "delegate"];

/// ツールの実行前の判定。
pub fn pre_tool_use(root: &Path, input: &Input, tool_version: &str) -> Decision {
    match input.tool_name.as_str() {
        "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => {
            let mut p = input.input_str("file_path");
            if p.is_empty() {
                p = input.input_str("notebook_path");
            }
            let Some(rel) = rel_path_from(root, &cwd_of(root, input), &p) else { return Decision::default() };
            let d = protected_path(&rel);
            if !d.deny.is_empty() {
                return d;
            }
            let d = stage_gate(root, &rel, tool_version);
            if !d.deny.is_empty() {
                return d;
            }
            Decision { deny: String::new(), context: contract_context(root, &rel, &input.session_id) }
        }
        "Bash" => {
            let cmd = input.input_str("command");
            // 相対パスは、AI の作業フォルダーから（コマンドの中の cd も追う）
            let mut cwd = cwd_of(root, input);
            for c in split(&cmd) {
                if c.args.first().is_some_and(|a| a == "cd" || a == "pushd")
                    && let Some(to) = c.args[1..].iter().find(|a| !a.starts_with('-'))
                {
                    cwd = if to.starts_with('/') || Path::new(to).is_absolute() { clean(&slash(to)) } else { clean(&format!("{cwd}/{}", slash(to))) };
                    continue;
                }
                if c.args.len() >= 2 && is_sdh(&c.args[0]) && HUMAN_ONLY.contains(&c.args[1].as_str()) {
                    return deny(format!(
                        "sdh {} は人の端末でしか実行できません。AI のセッションからは実行しないでください。人に、端末で実行するよう依頼してください",
                        c.args[1]
                    ));
                }
                // 書き換えが語の上から分かるものは、Write・Edit と同じく、記録の保護と工程の順を確かめる
                for w in write_targets(&c) {
                    if let Some(rel) = rel_path_from(root, &cwd, &w) {
                        let d = protected_path(&rel);
                        if !d.deny.is_empty() {
                            return d;
                        }
                        let d = stage_gate(root, &rel, tool_version);
                        if !d.deny.is_empty() {
                            return d;
                        }
                    }
                }
            }
            // 語の上から分からない書き込み（python -c など）は、実行の後に bash_written で見つける。そのための時刻の印
            mark_bash_start(root);
            Decision::default()
        }
        _ => Decision::default(),
    }
}

fn is_sdh(a: &str) -> bool {
    let a = if cfg!(windows) { a.replace('\\', "/") } else { a.to_string() };
    let b = base(&a);
    b == "sdh" || b == "sdh.exe"
}

/// Go の filepath.Clean（/ 区切り）。
fn clean(p: &str) -> String {
    let abs = p.starts_with('/');
    let mut parts: Vec<&str> = vec![];
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|l| *l != "..") {
                    parts.pop();
                } else if !abs {
                    parts.push("..");
                }
            }
            s => parts.push(s),
        }
    }
    let j = parts.join("/");
    match (abs, j.is_empty()) {
        (true, _) => format!("/{j}"),
        (false, true) => ".".into(),
        (false, false) => j,
    }
}

fn slash(p: &str) -> String {
    if cfg!(windows) { p.replace('\\', "/") } else { p.to_string() }
}

/// AI の作業フォルダー。分からなければ（絶対パスでなければ）根。
fn cwd_of(root: &Path, input: &Input) -> String {
    if Path::new(&input.cwd).is_absolute() || input.cwd.starts_with('/') { clean(&slash(&input.cwd)) } else { clean(&slash(&root.to_string_lossy())) }
}

/// 作業フォルダー cwd から見たパス p の、根からの相対パス。
fn rel_path_from(root: &Path, cwd: &str, p: &str) -> Option<String> {
    if p.is_empty() || Path::new(p).is_absolute() || p.starts_with('/') { rel_path(root, p) } else { rel_path(root, &format!("{cwd}/{}", slash(p))) }
}

/// 根からの相対パス（/ 区切り）。根の外なら None。
pub fn rel_path(root: &Path, p: &str) -> Option<String> {
    if p.is_empty() {
        return None;
    }
    let r = clean(&slash(&root.to_string_lossy()));
    let p = slash(p);
    let full = if Path::new(&p).is_absolute() || p.starts_with('/') { clean(&p) } else { clean(&format!("{r}/{p}")) };
    let rel = if full == r {
        ".".to_string()
    } else if r == "." && !full.starts_with('/') {
        full
    } else {
        // 根の外なら None（Go の filepath.Rel は .. で始まる）
        full.strip_prefix(&format!("{}/", r.trim_end_matches('/')))?.to_string()
    };
    if rel.starts_with("..") {
        return None;
    }
    Some(rel)
}

fn protected_path(rel: &str) -> Decision {
    for p in PROTECTED {
        if rel == *p || (p.ends_with('/') && rel.starts_with(p)) {
            return deny(format!("{rel} は sdh コマンドだけが書く記録です。AI は書き換えません"));
        }
    }
    Decision::default()
}

/// 検査範囲のコードを書く前に、そのファイルの約束（sdh contract）を文脈として返す。
/// コンテキストの対応が無いファイル・検査範囲の外のファイルには返さない。
/// 同じセッションで、同じファイルに同じ約束を渡したことがあれば、もう渡さない（文脈を食い潰さないため）。
fn contract_context(root: &Path, rel: &str, session: &str) -> String {
    let Ok((s, _)) = crate::spec::load(root) else { return String::new() };
    let c = crate::contract::build(&s, rel);
    if c.context.is_empty() || !c.in_field {
        return String::new();
    }
    let body = crate::contract::truncate(&crate::contract::to_text(&c), CONTRACT_MAX_CHARS, rel);
    let text = format!("sdh contract：このファイルを書くときに守る約束です（仕様から集めたもの。判定は sdh check）。\n{body}");
    if !session.is_empty() && !first_time(root, session, rel, &text) {
        return String::new();
    }
    text
}

/// このセッションで、このファイルに、この約束を渡すのが初めてか。初めてなら記録する。記録できなくても渡す。
fn first_time(root: &Path, session: &str, rel: &str, text: &str) -> bool {
    let name: String = session.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    if name.is_empty() || !ensure_dir(root) {
        return true;
    }
    let dir = join(root, CONTRACT_SEEN_DIR);
    if std::fs::create_dir_all(&dir).is_err() {
        return true;
    }
    let p = dir.join(name);
    let line = format!("{rel}\t{}", telescope::digest(text.as_bytes()));
    let seen = std::fs::read_to_string(&p).unwrap_or_default();
    if seen.lines().any(|l| l == line) {
        return false;
    }
    use std::io::Write as _;
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(&p) {
        let _ = writeln!(f, "{line}");
    }
    true
}

/// 前の工程の審査・承認が無いのに、次の工程の成果物を書くことを止める。
fn stage_gate(root: &Path, rel: &str, tool_version: &str) -> Decision {
    let Ok((s, _)) = crate::spec::load(root) else { return Decision::default() };
    let need = if rel == "spec/strategic/context-map.yaml" {
        // 検査範囲はコンテキストの名前を context-map から引くので、検査範囲の工程で名前を登録できるようにする。
        // 中身（関係・変換）は strategy の審査で確かめる
        return Decision::default();
    } else if rel.starts_with("spec/strategic/") || rel.starts_with("spec/flows/") {
        "field"
    } else if rel.starts_with("spec/contexts/") || rel == "spec/laws.yaml" || rel == "spec/polestars.yaml" {
        "strategy"
    } else if rel.starts_with("spec/features/") {
        "model"
    } else if rel.starts_with("spec/") || rel.starts_with(".sdh/") {
        return Decision::default();
    } else {
        let Some(code) = s.field.as_ref().and_then(|f| f.value.code.as_ref()) else { return Decision::default() };
        let mut in_field = false;
        for inc in &code.include {
            if telescope::match_path(inc, rel) {
                in_field = true;
            }
        }
        for ex in &code.exclude {
            if telescope::match_path(ex, rel) {
                in_field = false;
            }
        }
        if !in_field {
            return Decision::default();
        }
        // 検査範囲のコードは、機能仕様（機能全部）の承認が有効なときだけ書く。
        // 失効していても、確かめた回数が目安に達していて、実装と検証の確かめにまとめられるなら書ける（04 の「確かめの回数と見直し」）
        if !s.features.is_empty()
            && (signoff::evaluate(&s, "feature", tool_version).status == signoff::VALID || folds_into(&s, "verify", tool_version))
        {
            return Decision::default();
        }
        return deny(format!("{rel} は検査範囲のコードですが、承認の有効な機能仕様がありません。先に機能仕様の承認を受けてください（sdh status）"));
    };
    let st = signoff::evaluate(&s, need, tool_version);
    if st.status == signoff::VALID {
        return Decision::default();
    }
    // 前の工程が失効していても、確かめた回数が目安に達していれば、その直しは今の工程の確かめにまとめるので、書ける
    let writing = signoff::STAGES.iter().find(|x| x.previous == need).map(|x| x.name).unwrap_or("");
    if !writing.is_empty() && folds_into(&s, writing, tool_version) {
        return Decision::default();
    }
    let now = match st.status.as_str() {
        signoff::STALE => "失効",
        signoff::MISSING => "まだ",
        _ => "",
    };
    deny(format!("{rel} を書く前に、{need} の{}が要ります（今は{now}）。sdh status で確認してください", signoff::kind_text(&st.kind)))
}

/// 前の工程の有効でない確かめを、工程 writing の確かめにまとめられるか（前に確かめたことがあり、回数が目安に達している）。
fn folds_into(s: &crate::spec::Spec, writing: &str, tool_version: &str) -> bool {
    match signoff::plan_fold(s, writing, tool_version) {
        Ok(fold) => !fold.is_empty() && fold.iter().all(|b| signoff::latest_record(&s.root, b).is_some()),
        Err(_) => false,
    }
}

/// Bash の実行の直前の時刻の印（根からの相対パス）。リポジトリには含めない（.sdh/log/ の下）。
const BASH_MARK: &str = ".sdh/log/bash-start";

fn mark_bash_start(root: &Path) {
    let p = join(root, BASH_MARK);
    if !log::ensure_dir(root) {
        return;
    }
    // Go の time.RFC3339Nano と同じく、秒の端数の後ろの 0 は書かない
    let mut t = crate::util::local_now().to_rfc3339_opts(chrono::SecondsFormat::Nanos, true);
    if let Some(dot) = t.find('.') {
        let end = t[dot..].find(|c: char| !c.is_ascii_digit() && c != '.').map_or(t.len(), |i| dot + i);
        let frac = t[dot + 1..end].trim_end_matches('0').to_string();
        let rest = t[end..].to_string();
        t = if frac.is_empty() { format!("{}{rest}", &t[..dot]) } else { format!("{}.{frac}{rest}", &t[..dot]) };
    }
    // 2 行目から：この時点でもう消えている記録（実行の後に、消した記録を見分けるため）
    for f in deleted_records(root) {
        t.push('\n');
        t.push_str(&f);
    }
    let _ = std::fs::write(&p, t);
}

/// Bash の実行の後に、その間に書き換わったファイルのうち、工程の順に反するもの
/// （承認の有効な機能仕様が無いのに書いたコード、sdh コマンドだけが書く記録など）を返す。
/// python -c やスクリプトで書いた場合のように、コマンドの語からは書き込みが分からないものを見つけるため。
/// 書き換わったかは、ファイルの更新の時刻が、実行の直前の印より後かで決める。
pub fn bash_written(root: &Path, tool_version: &str) -> Vec<String> {
    let Ok(b) = std::fs::read_to_string(join(root, BASH_MARK)) else { return vec![] };
    let mut mark = b.lines();
    let Ok(start) = chrono::DateTime::parse_from_rfc3339(mark.next().unwrap_or("").trim()) else { return vec![] };
    let start: SystemTime = start.into();
    let Ok((s, _)) = crate::spec::load(root) else { return vec![] };
    let mut cands: Vec<String> = vec![];
    if let Some(code) = s.field.as_ref().and_then(|f| f.value.code.as_ref()) {
        cands.extend(Scope::new(root, Some(code)).files);
    }
    for dir in ["spec", ".sdh/attest"] {
        let mut fs = vec![];
        walk_files(&join(root, dir), &|_| false, &mut fs);
        cands.extend(fs.into_iter().map(|f| format!("{dir}/{f}")));
    }
    let mut bad = vec![];
    // 消した記録：ファイルが無いので時刻では分からない。実行の前には消えていなかったものだけを咎める（人が sdh undo で消したものは咎めない）
    let before: std::collections::BTreeSet<&str> = mark.collect();
    for rel in deleted_records(root) {
        if !before.contains(rel.as_str()) {
            bad.push(format!("{rel} は sdh コマンドだけが書く記録です。AI は消しません"));
        }
    }
    for rel in cands {
        let abs = join(root, &rel);
        let Ok(md) = std::fs::metadata(&abs) else { continue };
        if !md.modified().is_ok_and(|t| t > start) {
            continue;
        }
        if same_as_head(root, &rel, &abs) {
            continue; // 元に戻した（git checkout など）。中身は最後のコミットと同じ
        }
        let d = protected_path(&rel);
        if !d.deny.is_empty() {
            // sdh attest は AI が実行してよい（受領証は sdh コマンドが書く）。Bash の中で sdh コマンドが書いた記録は、ここでは咎めない
            // sdh review・sdh resolve も同じ（AI レビューの記録・要判断事項の対処の記録は sdh コマンドが書く）
            if rel.starts_with(".sdh/attest/") || rel.starts_with("spec/reviews/") || rel.starts_with("spec/resolutions/") {
                continue;
            }
            // sdh panel も AI が実行してよい。合議の記録と、合議が通ったときの審査・承認の記録は、委任と票から確かめ直せるものだけ咎めない
            if written_by_panel(&s, &rel) {
                continue;
            }
            bad.push(d.deny);
            continue;
        }
        let d = stage_gate(root, &rel, tool_version);
        if !d.deny.is_empty() {
            bad.push(d.deny);
        }
    }
    bad
}

/// sdh panel が書いた記録として、筋が通っているか。
///   - 合議の記録（spec/panels/）：形と置き場所が合い、根拠にした委任が spec/delegations.yaml にあり、ストーリーが同じで、
///     委任の後・やめられる前の日時であること（通らなかった合議の記録も sdh panel が書く）
///   - 審査・承認の記録（spec/examinations/・spec/approvals/）：確かめた人が ai-panel で、置き場所が合い、
///     合議の記録と委任から確かめ直して問題が無いこと（CI の sdh ci signoffs と同じ確かめ。git の履歴は見ない）
///
/// 人の記録（sdh examine・sdh approve が書くもの）は、確かめた人が ai-panel ではないので、ここでは通さない。
fn written_by_panel(s: &crate::spec::Spec, rel: &str) -> bool {
    let Ok(b) = std::fs::read(join(&s.root, rel)) else { return false };
    let text = String::from_utf8_lossy(&b);
    if rel.starts_with(&format!("{}/", signoff::PANELS_DIR)) {
        let Ok(p) = crate::yaml::from_str::<signoff::Panel>(&text) else { return false };
        if p.format != signoff::PANEL_FORMAT || signoff::panel_path(&p.bundle) != rel {
            return false;
        }
        let Ok(ds) = signoff::load_delegations(&s.root) else { return false };
        return ds.delegations.iter().any(|d| {
            d.at == p.delegation && d.story == p.story && signoff::not_after(&d.at, &p.at) && (d.revoked_at.is_empty() || !signoff::not_after(&d.revoked_at, &p.at))
        });
    }
    if !(rel.starts_with("spec/examinations/") || rel.starts_with("spec/approvals/")) {
        return false;
    }
    let Ok(rec) = crate::yaml::from_str::<signoff::Record>(&text) else { return false };
    rec.by == signoff::PANEL_BY
        && rec.via.is_empty()
        && signoff::record_path(&rec.kind, &rec.bundle) == rel
        && signoff::panel_record_problems(s, &rec, None).is_empty()
}

/// 最後のコミットにあって、手元で消えている記録（保護しているファイル）。
fn deleted_records(root: &Path) -> Vec<String> {
    let out = crate::gitx::run(root, &["diff", "--name-only", "--no-renames", "--relative", "-z", "--diff-filter=D", "HEAD", "--", "spec", ".sdh/attest"]).unwrap_or_default();
    out.split('\0').filter(|f| !f.is_empty() && !protected_path(f).deny.is_empty()).map(str::to_string).collect()
}

/// ファイルの中身が、最後のコミットの中身と同じか。
fn same_as_head(root: &Path, rel: &str, abs: &Path) -> bool {
    let Ok(head) = crate::gitx::run(root, &["rev-parse", &format!("HEAD:./{rel}")]) else { return false };
    let Ok(b) = std::fs::read(abs) else { return false };
    signoff::blob_id(&b) == head.trim() || signoff::file_blob_id(root, &b) == head.trim()
}

/// ツールの実行後の判定。
///   - Bash：実行の間に、工程の順に反して書き換わったファイルがあれば、元に戻すよう AI に返す
///   - Write・Edit：AI の目視を書いた後に、形・出典・ハッシュ値の誤りを AI に返す
pub fn post_tool_use(root: &Path, input: &Input, tool_version: &str) -> Decision {
    if input.tool_name == "Bash" {
        let mut bad = bash_written(root, tool_version);
        if bad.is_empty() {
            return Decision::default();
        }
        if bad.len() > 5 {
            let more = bad.len() - 5;
            bad.truncate(5);
            bad.push(format!("ほか {more} 件"));
        }
        return deny(format!(
            "Bash で、書いてはならない時点のファイルを書き換えました。書き換えを元に戻し（git checkout などで）、必要な審査・承認を人に頼んでから書いてください：{}",
            bad.join("／")
        ));
    }
    if !matches!(input.tool_name.as_str(), "Write" | "Edit" | "MultiEdit") {
        return Decision::default();
    }
    let p = input.input_str("file_path");
    let Some(rel) = rel_path(root, &p) else { return Decision::default() };
    if !rel.starts_with(&format!("{}/", visual::DIR)) {
        return Decision::default();
    }
    let bad: Vec<String> =
        visual::load(root).into_iter().filter(|e| e.file == rel && e.status == visual::STATUS_INVALID).map(|e| format!("{} 行目：{}", e.line, e.reason)).collect();
    if bad.is_empty() {
        return Decision::default();
    }
    deny(format!("{rel} の目視に誤りがあります。直してください：{}", bad.join("／")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::Duration;

    fn setup(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("sdh-hook-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let w = |p: &str, s: &str| {
            let p = root.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, s).unwrap();
        };
        w("spec/harness.yaml", "format: sdh/harness@1\n");
        w("spec/field.yaml", "format: sdh/field@1\ncontexts: [a]\ncode:\n  include: [src/**]\n");
        w("spec/strategic/context-map.yaml", "format: sdh/context-map@1\ncontexts:\n  - { name: a }\n");
        root
    }

    fn tool(name: &str, kv: &[(&str, &str)]) -> Input {
        Input { tool_name: name.into(), tool_input: Value::map(kv.iter().map(|(k, v)| (k.to_string(), Value::str(*v)))), ..Default::default() }
    }

    #[test]
    fn contract_given_once_per_session() {
        let root = setup("contract");
        std::fs::write(
            root.join("spec/field.yaml"),
            "format: sdh/field@1\ncontexts: [a]\ncode:\n  include: [src/**]\n  contexts:\n    - { match: \"src/a/**\", context: a, layer: domain }\n",
        )
        .unwrap();
        std::fs::write(root.join("spec/strategic/context-map.yaml"), "format: sdh/context-map@1\ncontexts:\n  - { name: a, layers: [domain, infrastructure] }\n").unwrap();
        let first = contract_context(&root, "src/a/x.go", "S1");
        assert!(first.contains("コンテキスト a・層 domain") && first.contains("infrastructure に依存しない"), "{first}");
        assert_eq!(contract_context(&root, "src/a/x.go", "S1"), "", "同じセッションには、同じ約束を 2 回渡しません");
        assert_eq!(contract_context(&root, "src/a/x.go", "S2"), first, "別のセッションには渡します");
        assert_eq!(contract_context(&root, "src/b/y.go", "S1"), "", "コンテキストの対応が無いファイルには渡しません");
        assert_eq!(contract_context(&root, "README.md", "S1"), "", "検査範囲の外には渡しません");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pre_tool_use_cases() {
        let root = setup("pre");
        let abs = root.join("spec/approvals/model.yaml").to_string_lossy().into_owned();
        let cases: Vec<(&str, Input, bool)> = vec![
            ("承認の記録を書く", tool("Write", &[("file_path", &abs)]), true),
            ("受領証を書く", tool("Edit", &[("file_path", ".sdh/attest/abc.json")]), true),
            ("sdh approve を実行", tool("Bash", &[("command", "cd x && sdh approve model")]), true),
            ("sdh approve を grep するだけ", tool("Bash", &[("command", r#"grep -rn "sdh approve" docs"#)]), false),
            ("sdh check は許す", tool("Bash", &[("command", "sdh check --format json")]), false),
            ("シェルで承認の記録に書く", tool("Bash", &[("command", "echo x >> spec/acceptances.yaml")]), true),
            ("AI レビューの記録を直接書く", tool("Write", &[("file_path", "spec/reviews/model.yaml")]), true),
            ("sdh review は AI が実行してよい", tool("Bash", &[("command", "sdh review --from .sdh/log/review-input.yaml model")]), false),
            ("AI に任せるのは人だけ", tool("Bash", &[("command", "sdh delegate --story STORY-0001 -y")]), true),
            ("sdh panel は AI が実行してよい", tool("Bash", &[("command", "sdh panel --from .sdh/log/panel-input.yaml field")]), false),
            ("委任の記録を直接書く", tool("Write", &[("file_path", "spec/delegations.yaml")]), true),
            ("合議の記録を直接書く", tool("Edit", &[("file_path", "spec/panels/field.yaml")]), true),
            ("ストーリーはいつでも書ける", tool("Write", &[("file_path", "spec/stories/STORY-0001.yaml")]), false),
            ("検査範囲の審査が無いのに戦略設計を書く", tool("Write", &[("file_path", "spec/strategic/glossary.yaml")]), true),
            ("検査範囲の審査の前でも context-map にコンテキストの名前を登録できる", tool("Write", &[("file_path", "spec/strategic/context-map.yaml")]), false),
            ("検査範囲は書ける", tool("Write", &[("file_path", "spec/field.yaml")]), false),
            ("承認された機能仕様が無いのに検査範囲のコードを書く", tool("Write", &[("file_path", "src/a/x.go")]), true),
            ("検査範囲の外のファイルは書ける", tool("Write", &[("file_path", "README.md")]), false),
            ("根の外は見ない", tool("Write", &[("file_path", "../x/spec/approvals/a.yaml")]), false),
        ];
        for (name, input, want) in cases {
            let d = pre_tool_use(&root, &input, "0.1.0");
            assert_eq!(!d.deny.is_empty(), want, "{name}: deny={:?}", d.deny);
        }
        let d = pre_tool_use(&root, &tool("Write", &[("file_path", "spec/strategic/glossary.yaml")]), "0.1.0");
        assert_eq!(d.deny, "spec/strategic/glossary.yaml を書く前に、field の審査が要ります（今はまだ）。sdh status で確認してください");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Bash の書き込み：語の上から分かるもの（> ・tee・sed -i・cp など）は実行の前に、
    /// 分からないもの（python -c など）は実行の後に、承認の有効な機能仕様が無いのに書いた検査範囲のコードを見つける。
    #[test]
    fn bash_writes() {
        let root = setup("bash"); // 機能仕様が無い（承認の有効な機能仕様が無い）
        std::fs::create_dir_all(root.join("src")).unwrap();
        for (cmd, want) in [
            ("cat > src/a.go <<EOF\npackage a\nEOF", true),
            ("tee src/a.go < /dev/null", true),
            ("sed -i 's/a/b/' src/a.go", true),
            ("sed -i.bak -e 's/a/b/' src/a.go", true),
            ("cp /tmp/x.go src/a.go", true),
            ("mv src/old.go /tmp/", true), // 元の場所から消える
            ("rm -f src/a.go", true),
            ("sed 's/a/b/' src/a.go", false),      // -i が無ければ読むだけ
            ("cp src/a.go /tmp/a.go", false),      // 検査範囲の外へ写すだけ
            ("echo x > /tmp/out.txt", false),      // 根の外
            ("grep -rn x src > notes.txt", false), // 検査範囲の外のファイル
            ("go test ./... 2>&1 | tail", false),
        ] {
            let d = pre_tool_use(&root, &tool("Bash", &[("command", cmd)]), "0.1.0");
            assert_eq!(!d.deny.is_empty(), want, "{cmd:?}: deny={:?}", d.deny);
        }

        // 実行の後：印の後に書き換わった検査範囲のコードを見つける。印の前のものは見ない
        std::fs::write(root.join("src/before.go"), "package a\n").unwrap();
        let f = std::fs::File::options().write(true).open(root.join("src/before.go")).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(60)).unwrap();
        drop(f);
        pre_tool_use(&root, &tool("Bash", &[("command", r#"python3 -c "...""#)]), "0.1.0");
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(root.join("src/by_python.go"), "package a\n").unwrap();
        let d = post_tool_use(&root, &tool("Bash", &[]), "0.1.0");
        assert!(d.deny.contains("src/by_python.go") && !d.deny.contains("src/before.go"), "実行の後の確認が違います：{:?}", d.deny);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 元に戻した（中身が最後のコミットと同じ）ファイルは、書き換えとして咎めない。
    #[test]
    fn bash_written_restored() {
        if std::process::Command::new("git").arg("--version").output().is_err() {
            eprintln!("git がありません");
            return;
        }
        let root = setup("restored");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/a.go"), "package a\n").unwrap();
        for args in [&["init", "-q"][..], &["add", "."], &["-c", "user.name=x", "-c", "user.email=x@x", "commit", "-qm", "x"]] {
            let out = std::process::Command::new("git").arg("-C").arg(&root).args(args).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        }
        pre_tool_use(&root, &tool("Bash", &[("command", "git checkout -- src/a.go")]), "0.1.0");
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(root.join("src/a.go"), "package a\n").unwrap(); // 同じ中身で書き直す
        let d = post_tool_use(&root, &tool("Bash", &[]), "0.1.0");
        assert_eq!(d.deny, "", "元に戻したのに咎めました");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// sdh panel（AI が実行してよい）が Bash の中で書いた合議の記録と、合議が通ったときの審査の記録は、実行の後に咎めない。
    /// 人の記録（確かめた人が ai-panel ではないもの）や、委任・票から確かめ直せない記録は、これまでどおり咎める。
    #[test]
    fn bash_written_by_panel() {
        let root = setup("panel");
        let delegated = "2026-12-21T10:00:00+09:00";
        let delegations = signoff::Delegations {
            format: signoff::DELEGATIONS_FORMAT.into(),
            delegations: vec![signoff::Delegation { story: "STORY-0001".into(), cycle: signoff::CYCLE_NEW.into(), by: "h@x".into(), at: delegated.into(), revoked_at: String::new() }],
        };
        signoff::save_delegations(&root, &delegations).unwrap();
        let (s, _) = crate::spec::load(&root).unwrap();
        let files = signoff::snapshot(&s, "field").unwrap();
        let vote = |name: &str, stance: &str| signoff::Vote { panelist: name.into(), stance: stance.into(), vote: signoff::VOTE_APPROVE.into(), reason: "よい".into(), concerns: vec![] };
        let panel = signoff::Panel {
            format: signoff::PANEL_FORMAT.into(),
            bundle: "field".into(),
            story: "STORY-0001".into(),
            delegation: delegated.into(),
            round: 1,
            result: signoff::RESULT_APPROVED.into(),
            at: "2026-12-21T11:00:00+09:00".into(),
            tool_version: "0.1.0".into(),
            files: files.clone(),
            votes: vec![
                vote("advocate-1", signoff::STANCE_ADVOCATE),
                vote("advocate-2", signoff::STANCE_ADVOCATE),
                vote("neutral-1", signoff::STANCE_NEUTRAL),
                vote("skeptic-1", signoff::STANCE_SKEPTIC),
                vote("skeptic-2", signoff::STANCE_SKEPTIC),
            ],
        };
        let rec = signoff::Record {
            format: signoff::FORMAT.into(),
            kind: signoff::KIND_EXAMINATION.into(),
            bundle: "field".into(),
            by: signoff::PANEL_BY.into(),
            at: panel.at.clone(),
            tool_version: "0.1.0".into(),
            files,
            round: 1,
            epoch: 0,
            via: String::new(),
        };
        let run = |panel: &signoff::Panel, rec: &signoff::Record| {
            pre_tool_use(&root, &tool("Bash", &[("command", "sdh panel --from .sdh/log/panel-input.yaml field")]), "0.1.0");
            std::thread::sleep(Duration::from_millis(20));
            signoff::save_panel(&root, panel).unwrap();
            signoff::save(&root, rec).unwrap();
            post_tool_use(&root, &tool("Bash", &[]), "0.1.0").deny
        };

        assert_eq!(run(&panel, &rec), "", "sdh panel が書いた合議・審査の記録を咎めました");

        let human = signoff::Record { by: "h@x".into(), ..rec.clone() };
        let d = run(&panel, &human);
        assert!(d.contains("spec/examinations/field.yaml") && !d.contains("spec/panels/"), "人の審査の記録を Bash で書いたのに咎めませんでした：{d:?}");

        let rejected = signoff::Panel { result: signoff::RESULT_REJECTED.into(), ..panel.clone() };
        let d = run(&rejected, &rec);
        assert!(d.contains("spec/examinations/field.yaml") && !d.contains("spec/panels/"), "通らなかった合議で審査の記録を書いたのに咎めませんでした：{d:?}");

        let no_delegation = signoff::Panel { delegation: "2026-12-20T10:00:00+09:00".into(), ..panel.clone() };
        let d = run(&no_delegation, &rec);
        assert!(d.contains("spec/panels/field.yaml") && d.contains("spec/examinations/field.yaml"), "委任の無い合議の記録を咎めませんでした：{d:?}");

        let revoked = signoff::Delegations {
            delegations: vec![signoff::Delegation { revoked_at: "2026-12-21T10:30:00+09:00".into(), ..delegations.delegations[0].clone() }],
            ..delegations.clone()
        };
        signoff::save_delegations(&root, &revoked).unwrap();
        // 委任の記録は、実行の前に書き換わったもの（人が sdh delegate --revoke で書いた）として、印の前の時刻にする
        let f = std::fs::File::options().write(true).open(root.join(signoff::DELEGATIONS_PATH)).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(60)).unwrap();
        drop(f);
        let d = run(&panel, &rec);
        assert!(d.contains("spec/panels/field.yaml") && d.contains("spec/examinations/field.yaml"), "やめられた委任の後の合議の記録を咎めませんでした：{d:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn visual_written() {
        let root = setup("visual");
        std::fs::create_dir_all(root.join(visual::DIR)).unwrap();
        std::fs::write(root.join(visual::DIR).join("a.ndjson"), "{\"kind\":\"x\"}\n").unwrap();
        let d = post_tool_use(&root, &tool("Write", &[("file_path", ".sdh/visual/a.ndjson")]), "0.1.0");
        assert_eq!(d.deny, ".sdh/visual/a.ndjson の目視に誤りがあります。直してください：1 行目：content が無いか、形が違う");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn input_and_log() {
        let v = crate::gojson::parse(r#"{"hook_event_name":"PreToolUse","tool_name":"Write","tool_input":{"file_path":"a"},"cwd":"/x","stop_hook_active":true}"#).unwrap();
        let i = Input::from_value(&v);
        assert_eq!((i.tool_name.as_str(), i.input_str("file_path").as_str(), i.cwd.as_str(), i.stop_hook_active), ("Write", "a", "/x", true));
        let root = setup("log");
        log(&root, "PreToolUse", "Bash", "a<b");
        let s = std::fs::read_to_string(root.join(LOG_PATH)).unwrap();
        assert!(s.starts_with("{\"at\":\"") && s.ends_with("\",\"event\":\"PreToolUse\",\"reason\":\"a\\u003cb\",\"tool\":\"Bash\"}\n"), "{s}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rel_paths() {
        let r = Path::new("/r/x");
        assert_eq!(rel_path(r, "a/../b").as_deref(), Some("b"));
        assert_eq!(rel_path(r, "/r/x/spec/a").as_deref(), Some("spec/a"));
        assert_eq!(rel_path(r, "/r/xy/a"), None);
        assert_eq!(rel_path(r, "../a"), None);
        assert_eq!(rel_path(r, "/r/x").as_deref(), Some("."));
    }
}

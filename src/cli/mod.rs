//! sdh のコマンド。判定・要チェック項目・本文の HTML は、入力だけで決まる（ネットワーク・AI・時刻・乱数など、入力の外にあるものを使わない）。
//! 受容の見直しの期限と比べる今日の日付も、時計を読まず、引数（--today）で受け取る。
//! 例外は sdh explain の音声だけ（判定に関わらないので、VOICEVOX と話し、要ればコンテナを起動する）。

mod externalcmd;
mod flags;
mod migrate;
mod scaffold;
pub mod democmd;
pub mod wordingcmd;
mod signoffcmd;
pub mod storycmd;

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use flags::Flags;

use crate::check;
use crate::gitx;
use crate::gojson::{self, ToJson, Value};
use crate::hook;
use crate::impact;
use crate::report;
use crate::show;
use crate::signoff;
use crate::spec;
use crate::visual;
use crate::serve;
use crate::voice;

/// sdh コマンドの版。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

// 終了コード。
/// 合格、条件付きの合格
pub const EXIT_OK: i32 = 0;
/// 不合格
pub const EXIT_FAIL: i32 = 1;
/// 使い方の誤り、検査ができない
pub const EXIT_USAGE: i32 = 2;

/// 入出力（テストで差し替える）。
pub struct Io<'a> {
    pub stdout: &'a mut dyn Write,
    pub stderr: &'a mut dyn Write,
    /// 確認の答えと、フックの JSON を読む入力。
    pub stdin: &'a mut dyn BufRead,
    /// 人の端末からかを確かめる。
    pub check_human: &'a dyn Fn() -> Result<(), String>,
}

/// コマンドを実行し、終了コードを返す。
pub fn run(args: &[String], io: &mut Io) -> i32 {
    let Some(cmd) = args.first() else {
        usage(io.stderr);
        return EXIT_USAGE;
    };
    let rest = &args[1..];
    match cmd.as_str() {
        "check" => cmd_check(rest, io),
        "observe" => cmd_observe(rest, io),
        "visual" => cmd_visual(rest, io),
        "examine" => signoffcmd::cmd_signoff(signoff::KIND_EXAMINATION, rest, io),
        "approve" => signoffcmd::cmd_signoff(signoff::KIND_APPROVAL, rest, io),
        "accept" => signoffcmd::cmd_accept(rest, io),
        "restart" => signoffcmd::cmd_restart(rest, io),
        "undo" => signoffcmd::cmd_undo(rest, io),
        "delegate" => signoffcmd::cmd_delegate(rest, io),
        "panel" => signoffcmd::cmd_panel(rest, io),
        "story" => storycmd::cmd_story(rest, io),
        "demo" => democmd::cmd_demo(rest, io),
        "wording" => wordingcmd::cmd_wording(rest, io),
        "status" => signoffcmd::cmd_status(rest, io),
        "impact" => cmd_impact(rest, io),
        "external" => externalcmd::cmd_external(rest, io),
        "init" => scaffold::cmd_init(rest, io),
        "new" => scaffold::cmd_new(rest, io),
        "why" => scaffold::cmd_why(rest, io),
        "contract" => cmd_contract(rest, io),
        "explain" => cmd_explain(rest, io),
        "review" => signoffcmd::cmd_review(rest, io),
        "resolve" => signoffcmd::cmd_resolve(rest, io),
        "attest" => signoffcmd::cmd_attest(rest, io),
        "recheck" => signoffcmd::cmd_recheck(rest, io),
        "ci" => signoffcmd::cmd_ci(rest, io),
        "migrate" => migrate::cmd_migrate(rest, io),
        "hook" => cmd_hook(rest, io),
        "version" | "--version" => {
            let _ = writeln!(io.stdout, "sdh {VERSION}");
            EXIT_OK
        }
        "help" | "-h" | "--help" => {
            usage(io.stdout);
            EXIT_OK
        }
        other => {
            let _ = writeln!(io.stderr, "不明なコマンドです: {other}");
            usage(io.stderr);
            EXIT_USAGE
        }
    }
}

fn usage(w: &mut dyn Write) {
    let _ = w.write_all(
        "使い方: sdh <コマンド> [オプション]

コマンド:
  init      spec/ のひな型を作る（作った直後に check が通る）
  new story|feature|flow|change|observation|adr   ひな型を、次の ID で作る（story は --as・--want・--so-that で、人の言葉をそのまま書ける）
  story [list|tree [<STORY-…>]] [--depth <n>] [--format text|mermaid]   ストーリーの一覧と、ストーリーから機能・要求・受入基準・コンテキスト・流れ・変更要求への関連を木にして出す
  why --law <法則> [--at <位置>]   指摘の根拠の経路を出す
  contract <ファイル>...   ファイルを書くときに守る約束（コンテキスト・層・依存してよい先・法則・規則・受入基準・設計判断）を、仕様から出す
  check     観測 → 判定 → 報告 を行う（--base <基点> で基点と比較する。--new-only で新たな指摘だけ。--today <日付> で受容の見直しの期限を確認する。--format text|json|sarif）
  observe   観測事実を集めて出す（判定はしない）
  visual verify   AI の目視の形・出典・ハッシュ値を確認し、古いものを一覧にする
  visual plan     目視が無い・古い部分を、今のハッシュ値と一緒に一覧にする
  impact <CHG または ID>   影響範囲と、見直し始める工程・確認し直す工程成果物を求める（--basis <根拠の参照先> で、法令・契約などの根拠から引く）
  external list [--format text|json]   外部のシステムの約束のコピーと、取得元・ハッシュ値の状態（ok・changed・missing）を一覧にする（sdh は取得しない。CI が読んでコピーを取り直す）
  status    工程のどこにいるか、審査・承認の状態と回数、次にすること、見直しの提案、どの変更要求の出典にもなっていない観測記録
  explain   サーバーを起動し、ブラウザーで、工程成果物の内容と解説（音声付き）を見る。--targets|--check|--kana <工程成果物> は台本を書くため
  examine <工程成果物>   審査する（人の端末だけ。書いた本人でもできる。承認の工程は、一人で通す条件を満たすときだけ。-y で確認を飛ばす）
  approve <工程成果物>   承認する（人の端末だけ。書いた人以外。-y で確認を飛ばす）
  delegate --story <STORY-…> [--change] [-y]   この作業（1 サイクル）の審査・承認を、AI の合議に任せる（人の端末だけ。--revoke でやめる）
  panel --from <票のファイル> <工程成果物>   AI の合議（賛成派 2・中立 1・反対派 2）の票を検査し、過半数が賛成なら審査・承認を記録する（任されている間だけ）
  demo [--check] [--no-voice] [<デモの台本>...]   デモの台本（demo/*.yaml）から、HTML と CSS だけのデモ（demo/*.html）と、VOICEVOX の読み上げの音声（demo/audio/。既定の声は四国めたん）を作る。ストーリーのデモを初めて書き直したときは、前のバージョン（HEAD）を初期版（demo/story-<STORY>-initial.yaml）として残す。--check は、台本の形・HTML が台本と合っているか・音声が揃っているかだけを確認する
  wording [--list] [<ファイル>...]   無理に和語にした言い方（「写す」「版」など、技術用語として一般的な表記があるもの）を、言い換えの辞書で探す（既定はストーリー・仕様・デモと解説の台本）。--list は辞書の一覧。案件の語は .sdh/wording.yaml
  review [--from <結果のファイル>] <工程成果物>   AI レビュアーの結果を、内容のハッシュ値と一緒に記録する（一人で通すときの証拠）
  resolve [--note <直したこと>] <工程成果物> [<番号|鍵>]   要判断事項を直して対処したことを残す（項目を省くと、項目と前の対処の一覧）
  accept --law <法則> --at <位置> --reason <理由> [--until <日付>]   警告を受け容れる（人の端末だけ。--until は見直しの期限）
  restart [<工程>] --reason <理由>   工程を一から見直す（人の端末だけ。工程を省くと直しの起点から。その工程から後の確認の回数を 0 にする）
  undo [-y]   いちばん新しい審査・承認を取り消し、前の記録に復元する（人の端末だけ。記録した本人だけ。新しいものから順に復元できる）
  attest -- <テストのコマンド>   テストを実行して受領証を残す
  recheck [--n <数>]   CI で、受領証のテストの一部を再実行して照合する
  ci signoffs   CI で、追加された審査・承認の記録を確認する（承認した人と書いた人が別か。一人で通した記録は、条件・信頼する作者・AI レビューの記録）
  migrate   仕様の形式を新しいバージョンに移す
  hook pre-tool-use|post-tool-use|stop   Claude Code のフックから呼ばれ、許可・拒否を返す
  version   sdh コマンドのバージョンを出す

共通のオプション:
  --root <パス>   リポジトリの根（spec/ の親）。既定はカレント
"
        .as_bytes(),
    );
}

fn root_of(f: &Flags) -> PathBuf {
    PathBuf::from(f.str("root"))
}

/// --today の説明。
const TODAY_USAGE: &str = "今日の日付（YYYY-MM-DD）。受容の見直しの期限を過ぎたかを、この日付と比較する。渡さなければ確認せず、未観測として出す";

/// --today（今日の日付）を読む。渡されていなければ None。日付として読めなければ、誤りを書いて Err。
fn today_of(f: &Flags, stderr: &mut dyn Write) -> Result<Option<String>, ()> {
    let t = f.str("today");
    if t.is_empty() {
        return Ok(None);
    }
    if !crate::util::is_date(&t) {
        let _ = writeln!(stderr, "--today は YYYY-MM-DD の日付です: {t}");
        return Err(());
    }
    Ok(Some(t))
}

fn report_err(stderr: &mut dyn Write, err: &dyn std::fmt::Display) -> i32 {
    let msg = err.to_string();
    if msg == spec::NoSpec.to_string() {
        let _ = writeln!(stderr, "spec/ がありません。--root でリポジトリの根を指定してください");
    } else {
        let _ = writeln!(stderr, "{msg}");
    }
    EXIT_USAGE
}

/// sdh explain。サーバーを立て、ブラウザーで、工程成果物の中身と解説（台本を、本文を指しながら読み上げる）を見られるようにする。
/// 音声はサーバーが VOICEVOX で作る。判定に関わらないので、sdh で唯一、入力の外（VOICEVOX・コンテナの実行環境）を使う。
/// AI が台本を書くための --targets・--check・--kana は、工程成果物を指定する。
fn cmd_explain(args: &[String], io: &mut Io) -> i32 {
    // URL を指定されていなければ（--url も環境変数 VOICEVOX_URL も無い）、この PC と、コンテナの中からホストを指す名前を探す
    let url_default = std::env::var("VOICEVOX_URL").ok().filter(|v| !v.is_empty()).unwrap_or_default();
    let mut fs = Flags::new("explain");
    fs.string("root", ".", "リポジトリの根")
        .int("port", 8765, "待ち受けるポート（使われていれば、次の番号を順に 10 個まで試す）")
        .bool("no-open", "ブラウザーを開かない")
        .string("url", &url_default, "VOICEVOX ENGINE の URL（環境変数 VOICEVOX_URL でも指定できる）。既定は、この PC（http://127.0.0.1:50021）と、開発コンテナの中からホストを指す名前（host.containers.internal・host.docker.internal）を探す")
        .string("runtime", "", "VOICEVOX を起動するコンテナの実行環境（docker・podman・nerdctl）。既定は、動いているものを順に探す")
        .int("wait", 180, "VOICEVOX の起動を待つ秒数（イメージの取得の時間は含まない）")
        .bool("targets", "台本を書くために、本文のハッシュ値と、台本が指せる本文の場所（id と見出し）を出す（工程成果物を指定）")
        .string("base", "", "--targets で、変える前と比較する基点（git のコミット・枝・タグ）。変更の解説を書くときに使う")
        .bool("check", "台本の形とハッシュ値を確認する（工程成果物を指定）")
        .bool("kana", "台本の読み（カナ）を出す。読み違いを探す（工程成果物を指定。VOICEVOX を使う）")
        .bool("stop", "sdh コマンドが起動した VOICEVOX（コンテナ、またはこの PC に入れたもの）を停止する")
        .bool("export", "全部の工程成果物の全体解説・要チェック項目を、音声ごと 1 つの zip に出力する（持ち出して、サーバー無しで読める）")
        .bool("no-voice", "--export で、解説と図の読み上げの音声を作らず、入れない（デモの音声は入れる）")
        .string("out", "", "--export で出力する zip（既定は .sdh/explain/export/sdh-explain.zip）");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let usage = "使い方: sdh explain（サーバーを起動する）| sdh explain --export | sdh explain --targets|--check|--kana <工程成果物> | sdh explain --stop";
    if fs.flag("stop") {
        if voice::stop(&fs.str("runtime")) {
            let _ = writeln!(io.stderr, "停止しました：{}", voice::CONTAINER);
        } else {
            let _ = writeln!(io.stderr, "sdh コマンドが起動したコンテナ（{}）は動いていません", voice::CONTAINER);
        }
        return EXIT_OK;
    }
    let auto = fs.str("url").is_empty();
    let u = match voice::Url::parse(if auto { voice::DEFAULT_URL.to_string() } else { fs.str("url") }.as_str()) {
        Ok(u) => u,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let wait = std::time::Duration::from_secs(fs.int_value("wait").max(0) as u64);
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    if fs.flag("export") {
        if !fs.args().is_empty() {
            let _ = writeln!(io.stderr, "{usage}（--export は、全部の工程成果物を出力するので、工程成果物を指定しません）");
            return EXIT_USAGE;
        }
        let out = if fs.str("out").is_empty() {
            let d = root.join(show::EXPLAIN_DIR).join("export");
            // 書き出したものはコミットしない（フォルダーの中の .gitignore で、フォルダーごと外す）
            let _ = std::fs::create_dir_all(&d).and_then(|_| {
                let g = d.join(".gitignore");
                if g.exists() { Ok(()) } else { std::fs::write(g, "# sdh explain --export が置く。出力した zip はコミットしない\n*\n") }
            });
            d.join("sdh-explain.zip")
        } else {
            std::path::PathBuf::from(fs.str("out"))
        };
        let gaps = show::script_gaps(&s);
        if !gaps.is_empty() {
            let list = gaps.iter().map(|(b, why)| format!("{b}（{why}）")).collect::<Vec<_>>().join("、");
            let _ = writeln!(io.stderr, "[注意] 解説の台本を書く・書き直す必要がある工程成果物があります：{list}。このまま出力すると、その解説は再生できません（AI に /sdh:sdh-run で「解説を zip にして」と頼むと、台本を書いてから出力します）");
        }
        let cfg = serve::Config { root, version: VERSION.to_string(), url: u, auto, runtime: fs.str("runtime"), wait };
        return match serve::export(cfg, fs.flag("no-voice"), &out, io.stderr) {
            Ok((pages, fail)) => {
                let _ = writeln!(io.stdout, "出力しました：{}（ページ {pages}。展開して index.html を開くと、サーバー無しで読めます）", out.display());
                if fail > 0 {
                    let _ = writeln!(io.stderr, "エラー：音声を {fail} 件作れませんでした（そのセリフは字幕だけで進みます）");
                    EXIT_FAIL
                } else {
                    EXIT_OK
                }
            }
            Err(e) => {
                let _ = writeln!(io.stderr, "エラー：{e}");
                EXIT_FAIL
            }
        };
    }
    let helper = fs.flag("targets") || fs.flag("check") || fs.flag("kana");
    if !helper {
        if !fs.args().is_empty() {
            let _ = writeln!(io.stderr, "{usage}（工程成果物は、ブラウザーの一覧から選びます）");
            return EXIT_USAGE;
        }
        let port = fs.int_value("port").clamp(1, 65535) as u16;
        let l = match serve::listen(port) {
            Ok(l) => l,
            Err(e) => {
                let _ = writeln!(io.stderr, "待ち受けられません（{port} から 10 個）：{e}");
                return EXIT_USAGE;
            }
        };
        let addr = l.local_addr().map(|a| a.port()).unwrap_or(port);
        let page = format!("http://127.0.0.1:{addr}/");
        let _ = writeln!(io.stdout, "{page} を開いてください（停止するときは Ctrl+C。起動した VOICEVOX は、音声を作り終えたら停止します。音声を作っている途中で停止して VOICEVOX が残ったときは sdh explain --stop）");
        let lan = lan_ip().map_or_else(|| "<この PC のアドレス>".to_string(), |a| a.to_string());
        let _ = writeln!(io.stdout, "LAN 内のほかの PC からは http://{lan}:{addr}/ で見られます（内容は認証なしで見えます）");
        let _ = io.stdout.flush();
        if !fs.flag("no-open") {
            open_browser(&page);
        }
        let cfg = serve::Config { root, version: VERSION.to_string(), url: u, auto, runtime: fs.str("runtime"), wait };
        serve::run(cfg, l, true, io.stderr);
        return EXIT_OK;
    }
    if fs.args().len() != 1 {
        let _ = writeln!(io.stderr, "{usage}");
        return EXIT_USAGE;
    }
    // --kana figures：図の読み上げ（sdh が仕様から作る聞かせる文）の読みを出す。読み違いは .sdh/explain/readings.yaml に `語: 読み` で書く
    if fs.flag("kana") && fs.args()[0] == "figures" {
        let mut jobs: std::collections::BTreeMap<String, crate::show::VoiceJob> = Default::default();
        let mut pages = vec![show::render_map(&s), show::system_overview(&s)];
        for b in crate::signoff::all_bundles(&s).into_iter().filter(|b| !b.contains(':')) {
            if let Ok(v) = show::build(&s, &b) {
                pages.push(show::render_design(&s, &v));
                for (k, _) in show::detail_parts(&s, &v) {
                    pages.push(show::render_detail(&s, &v, &k).html);
                }
            }
        }
        for h in &pages {
            for j in show::fig_jobs(h) {
                jobs.entry(j.audio.clone()).or_insert(j);
            }
        }
        let jobs: Vec<crate::show::VoiceJob> = jobs.into_values().collect();
        let (u, started) = match voice::ensure(&u, auto, &fs.str("runtime"), wait, io.stderr) {
            Ok(r) => (r.url, r.started),
            Err(e) => {
                let _ = writeln!(io.stderr, "{e}");
                return EXIT_USAGE;
            }
        };
        let _ = writeln!(io.stderr, "図の読み上げの文 {} 件の読みを出します（読み違いは .sdh/explain/readings.yaml に `語: 読み` で書く）", jobs.len());
        let bad = voice::kana_list(&u, &jobs, io.stdout, io.stderr);
        if let Some(rt) = started {
            let _ = voice::stop(&rt);
        }
        return if bad > 0 { EXIT_FAIL } else { EXIT_OK };
    }
    let v = match show::build(&s, &fs.args()[0]) {
        Ok(v) => v,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let path = show::script_path(&root, &v.bundle);
    if fs.flag("targets") {
        let base = fs.str("base");
        // 台本には、動かないコミットの ID を書く（枝やタグは動くので）
        let base = if base.is_empty() { base } else {
            match gitx::rev_parse(&root, &base) {
                Ok(id) => id,
                Err(e) => {
                    let _ = writeln!(io.stderr, "{e}");
                    return EXIT_USAGE;
                }
            }
        };
        let targets = match show::targets_with_base(&s, &v, &base) {
            Ok(t) => t,
            Err(e) => {
                let _ = writeln!(io.stderr, "{e}");
                return EXIT_USAGE;
            }
        };
        let _ = writeln!(io.stdout, "台本\t{}", path.display());
        let _ = writeln!(io.stdout, "fingerprint\t{}", show::fingerprint(&v));
        if !base.is_empty() {
            let _ = writeln!(io.stdout, "base\t{base}");
        }
        for (id, label) in targets {
            let _ = writeln!(io.stdout, "{id}\t{label}");
        }
        return EXIT_OK;
    }
    let e = match show::script_state(&s, &v.bundle) {
        show::ScriptState::Ok(e) => e,
        show::ScriptState::None => {
            let _ = writeln!(io.stderr, "台本がありません：{}", path.display());
            return EXIT_FAIL;
        }
        show::ScriptState::Problems(errs) => {
            let _ = writeln!(io.stderr, "台本 {} に問題があります：", path.display());
            for e in errs {
                let _ = writeln!(io.stderr, "  {e}");
            }
            return EXIT_FAIL;
        }
    };
    if fs.flag("check") {
        let _ = writeln!(io.stdout, "台本の形とハッシュ値は合っています：{}（{} セリフ）", path.display(), e.steps.len());
        // 無理に和語にした言い方（警告。判定は変えない）
        if let Ok(d) = crate::wording::load(&root) {
            for (n, st) in e.steps.iter().enumerate() {
                for h in crate::wording::scan(&d, &st.text) {
                    let _ = writeln!(io.stdout, "[言い換え] セリフ {}：「{}」→ {}{}", n + 1, h.found, h.r#use, if h.note.is_empty() { String::new() } else { format!("（{}）", h.note) });
                }
            }
        }
        return EXIT_OK;
    }
    // --kana
    let jobs = show::voice_jobs(&e);
    if jobs.is_empty() {
        let _ = writeln!(io.stderr, "台本に、音声で話す人（speaker のある voices）がいません");
        return EXIT_OK;
    }
    let (u, started) = match voice::ensure(&u, auto, &fs.str("runtime"), wait, io.stderr) {
        Ok(r) => {
            let _ = writeln!(io.stderr, "VOICEVOX {}（{}）", r.version, r.url);
            (r.url, r.started)
        }
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    let bad = voice::kana_list(&u, &jobs, io.stdout, io.stderr);
    // 字幕に、本文の英字の語を読み仮名で書いたものが無いか（字幕は本文と同じ表記で書き、読みは say に書く）
    // 本文の英字の語のうち、字幕に読み仮名で書かれやすいもの（ID や長い語は除き、数を絞る。VOICEVOX に 1 語ずつ問い合わせるため）
    let word_re = regex::Regex::new(r"\.?[A-Za-z][A-Za-z0-9_-]+").expect("正規表現");
    let id_re = regex::Regex::new(r"^[A-Z]+-[0-9]").expect("正規表現");
    let mut words: Vec<String> = v.files.iter().flat_map(|(_, t)| word_re.find_iter(t).map(|m| m.as_str().to_string()).collect::<Vec<_>>()).filter(|w| (2..=16).contains(&w.len()) && !id_re.is_match(w)).collect();
    words.sort();
    words.dedup();
    words.truncate(400);
    let speaker = jobs[0].speaker.clone();
    let texts: Vec<(usize, String)> = e.steps.iter().enumerate().map(|(i, st)| (i, st.text.clone())).collect();
    for w in voice::kana_leaks(&voice::readings(&u, &speaker, &words), &texts) {
        let _ = writeln!(io.stderr, "警告：{w}");
    }
    // 起動したコンテナは、使い終わったら止める（人が動かしていた VOICEVOX は止めない）
    if let Some(rt) = started
        && voice::stop(&rt)
    {
        let _ = writeln!(io.stderr, "起動した VOICEVOX を停止しました");
    }
    if bad > 0 { EXIT_FAIL } else { EXIT_OK }
}

/// ほかの PC から届くこの PC のアドレス（既定の経路で外へ出るときのアドレス。分からなければ None）。
/// UDP の connect は経路を選ぶだけで、何も送らない。
fn lan_ip() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

/// ブラウザーで開く（開けなくても止めない）。
fn open_browser(url: &str) {
    use std::process::{Command, Stdio};
    let tries: &[(&str, &[&str])] = if cfg!(windows) {
        &[("cmd", &["/C", "start", ""])]
    } else if cfg!(target_os = "macos") {
        &[("open", &[])]
    } else {
        &[("xdg-open", &[]), ("wslview", &[])]
    };
    for (cmd, pre) in tries {
        let ok = Command::new(cmd).args(*pre).arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok();
        if ok {
            return;
        }
    }
}

fn cmd_check(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("check");
    fs.string("root", ".", "リポジトリの根")
        .string("format", "text", "出力の形（text / json / sarif）。sarif は SARIF 2.1.0（GitHub の code scanning などに載せる）")
        .string("base", "", "比較する基点（git のコミット・枝・タグ）")
        .bool("new-only", "基点から新たに生じた指摘だけを出す（基点の既定は HEAD）")
        .string("today", "", TODAY_USAGE);
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let Ok(today) = today_of(&fs, io.stderr) else { return EXIT_USAGE };
    let format = fs.str("format");
    if !matches!(format.as_str(), "text" | "json" | "sarif") {
        let _ = writeln!(io.stderr, "--format は text・json・sarif のどれかです: {format}");
        return EXIT_USAGE;
    }
    let new_only = fs.flag("new-only");
    let mut base = fs.str("base");
    if new_only && base.is_empty() {
        base = "HEAD".into();
    }
    let root = root_of(&fs);
    let r = if !base.is_empty() {
        check::run_base_on(&root, &base, VERSION, new_only, today.as_deref())
    } else {
        check::run_on(&root, VERSION, today.as_deref()).map_err(|e| e.to_string())
    };
    let r = match r {
        Ok(r) => r,
        Err(e) => return report_err(io.stderr, &e),
    };
    let out = match format.as_str() {
        "json" => report::to_json(&r),
        "sarif" => {
            // 案件だけの法則の題を引くため（読めなくても、ID だけで出す）
            let s = spec::load(&root).ok().map(|x| x.0);
            crate::sarif::to_sarif(&r, s.as_ref(), VERSION)
        }
        _ => report::to_text(&r),
    };
    let _ = io.stdout.write_all(out.as_bytes());
    if r.verdict == report::VERDICT_FAIL { EXIT_FAIL } else { EXIT_OK }
}

/// sdh contract：ファイルごとの約束を、仕様から集めて出す（判定はしない）。
fn cmd_contract(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("contract");
    fs.string("root", ".", "リポジトリの根").string("format", "text", "出力の形（text / json）");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let format = fs.str("format");
    if format != "text" && format != "json" {
        let _ = writeln!(io.stderr, "--format は text か json です: {format}");
        return EXIT_USAGE;
    }
    if fs.args().is_empty() {
        let _ = writeln!(io.stderr, "使い方: sdh contract [--format text|json] <ファイル>...（ファイルは根からの相対パスか、絶対パス）");
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let mut out = vec![];
    for f in fs.args() {
        let Some(rel) = hook::rel_path(&root, f) else {
            let _ = writeln!(io.stderr, "リポジトリの根の外のファイルです: {f}");
            return EXIT_USAGE;
        };
        out.push(crate::contract::build(&s, &rel));
    }
    if format == "json" {
        let v = Value::Arr(out.iter().map(crate::contract::to_json).collect());
        let _ = writeln!(io.stdout, "{}", gojson::encode_indent(&v));
    } else {
        let texts: Vec<String> = out.iter().map(crate::contract::to_text).collect();
        let _ = io.stdout.write_all(texts.join("\n").as_bytes());
    }
    EXIT_OK
}

fn cmd_observe(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("observe");
    fs.string("root", ".", "リポジトリの根").string("origin", "", "出どころで絞る（spec / telescope / visual）");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    let (facts, problems) = match check::observe(&root_of(&fs), VERSION) {
        Ok(x) => x,
        Err(e) => return report_err(io.stderr, &e),
    };
    if !problems.is_empty() {
        let _ = writeln!(io.stderr, "仕様の形の問題が {} 件あります（sdh check で見られます）。読めた範囲の観測事実を出します", problems.len());
    }
    let origin = fs.str("origin");
    for f in &facts {
        if !origin.is_empty() && f.content.evidence.origin != origin {
            continue;
        }
        let _ = writeln!(io.stdout, "{}", compact_no_html(&f.to_json()));
    }
    EXIT_OK
}

/// Go の json.Encoder（SetEscapeHTML(false)、字下げなし）の 1 行。
fn compact_no_html(v: &Value) -> String {
    // marshal は HTML の文字を逃がすので、逃がさない形で書き直す
    let s = gojson::marshal(v);
    let bs = '\\';
    s.replace(&format!("{bs}u003c"), "<").replace(&format!("{bs}u003e"), ">").replace(&format!("{bs}u0026"), "&")
}

fn cmd_visual(args: &[String], io: &mut Io) -> i32 {
    let sub = args.first().map(String::as_str).unwrap_or("");
    if sub != "verify" && sub != "plan" {
        let _ = writeln!(io.stderr, "使い方: sdh visual verify|plan [--root <パス>] [--format text|json]");
        return EXIT_USAGE;
    }
    let mut fs = Flags::new(&format!("visual {sub}"));
    fs.string("root", ".", "リポジトリの根").string("format", "text", "出力の形（text / json）");
    if !fs.parse(&args[1..], io.stderr) {
        return EXIT_USAGE;
    }
    let root = root_of(&fs);
    if !root.join("spec").exists() {
        return report_err(io.stderr, &spec::NoSpec);
    }
    let json = fs.str("format") == "json";
    if sub == "plan" {
        let items = match check::visual_plan(&root) {
            Ok(x) => x,
            Err(e) => return report_err(io.stderr, &e),
        };
        if json {
            let _ = io.stdout.write_all(gojson::encode_indent(&items.to_json()).as_bytes());
            return EXIT_OK;
        }
        if items.is_empty() {
            let _ = writeln!(io.stdout, "目視が要る部分はありません");
        }
        for it in &items {
            let why = if it.reason == "stale" { "目視が古い" } else { "目視が無い" };
            let _ = writeln!(io.stdout, "{}  {why}  {}", it.file, it.digest);
        }
        return EXIT_OK;
    }
    let entries = visual::load(&root);
    let mut bad = 0;
    let mut rows: Vec<(String, String, String)> = vec![];
    for e in &entries {
        if e.status == visual::STATUS_INVALID {
            bad += 1;
        }
        if e.status != visual::STATUS_OK {
            rows.push((format!("{}:{}", e.file, e.line), e.status.clone(), e.reason.clone()));
        }
    }
    if json {
        let v = Value::Arr(
            rows.iter()
                .map(|(file, status, reason)| {
                    let mut kv = vec![("file".to_string(), Value::str(file)), ("status".to_string(), Value::str(status))];
                    if !reason.is_empty() {
                        kv.push(("reason".to_string(), Value::str(reason)));
                    }
                    Value::Obj(kv)
                })
                .collect(),
        );
        let _ = io.stdout.write_all(gojson::encode_indent(&v).as_bytes());
    } else {
        let _ = writeln!(io.stdout, "目視 {} 件：誤り {bad} 件、古い {} 件", entries.len(), rows.len() - bad);
        for (file, status, reason) in &rows {
            let label = if status == visual::STATUS_INVALID { "誤り" } else { "古い" };
            let _ = writeln!(io.stdout, "[{label}] {file}  {reason}");
        }
    }
    if bad > 0 { EXIT_FAIL } else { EXIT_OK }
}

/// sdh hook：Claude Code のフックから呼ばれ、標準入力の JSON を読んで、許可・拒否を返す。
fn cmd_hook(args: &[String], io: &mut Io) -> i32 {
    let ev = args.first().map(String::as_str).unwrap_or("");
    if args.len() != 1 || !matches!(ev, "pre-tool-use" | "post-tool-use" | "stop") {
        let _ = writeln!(io.stderr, "使い方: sdh hook pre-tool-use|post-tool-use|stop（標準入力に Claude Code のフックの JSON）");
        return EXIT_USAGE;
    }
    let mut src = String::new();
    let _ = io.stdin.read_to_string(&mut src);
    let input = match gojson::parse(&src) {
        Ok(v) => hook::Input::from_value(&v),
        Err(e) => {
            let _ = writeln!(io.stderr, "フックの入力を読めません: {e}");
            // 読めないときは止めない（フックの故障で作業を止めないため）。最後の検査は CI
            return EXIT_OK;
        }
    };
    let Some(root) = find_root(&input.cwd) else { return EXIT_OK };
    let emit = |io: &mut Io, v: Value| {
        let _ = writeln!(io.stdout, "{}", compact_no_html(&v));
    };
    match ev {
        "pre-tool-use" => {
            let d = hook::pre_tool_use(&root, &input, VERSION);
            if d.deny.is_empty() && !d.context.is_empty() {
                // 許可はせず（いつもの許可の確認に任せ）、ファイルの約束だけを AI に渡す
                let inner = Value::map([
                    ("hookEventName".to_string(), Value::str("PreToolUse")),
                    ("additionalContext".to_string(), Value::str(&d.context)),
                ]);
                emit(io, Value::map([("hookSpecificOutput".to_string(), inner)]));
            }
            if !d.deny.is_empty() {
                hook::log(&root, "PreToolUse", &input.tool_name, &d.deny);
                let inner = Value::map([
                    ("hookEventName".to_string(), Value::str("PreToolUse")),
                    ("permissionDecision".to_string(), Value::str("deny")),
                    ("permissionDecisionReason".to_string(), Value::str(&d.deny)),
                ]);
                emit(io, Value::map([("hookSpecificOutput".to_string(), inner)]));
            }
        }
        "stop" => {
            // 作業の終了時：この作業で新たに生じたエラーが残っていれば、終わらせずに戻す（05）。
            // 2 回目（戻した後）は止めない。止め続けると、AI が終われなくなるため。
            if input.stop_hook_active {
                return EXIT_OK;
            }
            // git が無い・コミットが無いときは判定しない
            let Ok(r) = check::run_base(&root, "HEAD", VERSION, true) else { return EXIT_OK };
            let mut errs: Vec<String> = r
                .findings
                .iter()
                .filter(|f| f.severity == report::SEVERITY_ERROR)
                .map(|f| format!("{} {} {}", f.law, f.trace.first().map(String::as_str).unwrap_or(""), f.message))
                .collect();
            if !errs.is_empty() {
                if errs.len() > 5 {
                    let more = errs.len() - 5;
                    errs.truncate(5);
                    errs.push(format!("ほか {more} 件"));
                }
                let reason = format!("この作業で新たに生じたエラーが残っています（sdh check --new-only）：{}", errs.join("／"));
                hook::log(&root, "Stop", "", &reason);
                emit(io, Value::map([("decision".to_string(), Value::str("block")), ("reason".to_string(), Value::str(&reason))]));
            }
        }
        _ => {
            let d = hook::post_tool_use(&root, &input, VERSION);
            if !d.deny.is_empty() {
                hook::log(&root, "PostToolUse", &input.tool_name, &d.deny);
                emit(io, Value::map([("decision".to_string(), Value::str("block")), ("reason".to_string(), Value::str(&d.deny))]));
            }
        }
    }
    EXIT_OK
}

/// dir から上にたどって、案件の根を探す。sdh の仕様（spec/harness.yaml か spec/field.yaml）のあるフォルダーを先に探し、
/// 無ければ spec/ のあるフォルダーにする（spec/ はテストの置き場などにも使う名前なので、途中の別の spec/ を根と間違えないため）。
fn find_root(dir: &str) -> Option<PathBuf> {
    let d = if dir.is_empty() { std::env::current_dir().ok()? } else { PathBuf::from(dir) };
    let up = |ok: &dyn Fn(&Path) -> bool| d.ancestors().find(|p| ok(p)).map(Path::to_path_buf);
    up(&|p| p.join("spec/harness.yaml").is_file() || p.join("spec/field.yaml").is_file()).or_else(|| up(&|p| p.join("spec").is_dir()))
}

/// sdh impact：変更要求か仕様の ID、または根拠（basis）の参照先から、影響範囲を求める。
fn cmd_impact(args: &[String], io: &mut Io) -> i32 {
    let mut fs = Flags::new("impact");
    fs.string("root", ".", "リポジトリの根")
        .string("format", "text", "出力の形（text / json）")
        .string("basis", "", "根拠（basis）の参照先。この文字列を参照先に含む根拠を持つ要素を起点にする");
    if !fs.parse(args, io.stderr) {
        return EXIT_USAGE;
    }
    // 起点は、ID か根拠の参照先のどちらか 1 つ。
    let basis = fs.str("basis");
    let by_basis = !basis.trim().is_empty();
    if fs.args().len() != usize::from(!by_basis) {
        let _ = writeln!(io.stderr, "使い方: sdh impact <CHG または ID>\n        sdh impact --basis <根拠の参照先>");
        return EXIT_USAGE;
    }
    let origin = if by_basis { impact::Origin::Basis(&basis) } else { impact::Origin::Id(&fs.args()[0]) };
    let root = root_of(&fs);
    let s = match spec::load(&root) {
        Ok((s, _)) => s,
        Err(e) => return report_err(io.stderr, &e),
    };
    let res = match impact::observe_and_compute(&s, VERSION, origin) {
        Ok(x) => x,
        Err(e) => {
            let _ = writeln!(io.stderr, "{e}");
            return EXIT_USAGE;
        }
    };
    if fs.str("format") == "json" {
        let _ = io.stdout.write_all(gojson::encode_indent(&res.to_json()).as_bytes());
        return EXIT_OK;
    }
    let _ = writeln!(io.stdout, "起点：{}", res.origin.join("・"));
    let mut section = |title: &str, xs: &[String]| {
        let _ = writeln!(io.stdout, "{title}：");
        if xs.is_empty() {
            let _ = writeln!(io.stdout, "  （なし）");
        }
        for x in xs {
            let _ = writeln!(io.stdout, "  {x}");
        }
    };
    if !res.basis.is_empty() {
        section("一致した根拠", &res.basis);
    }
    section("影響あり（仕様）", &res.spec);
    section("影響あり（コード）", &res.code);
    section("影響あり（テスト）", &res.tests);
    // 再実行するテスト：影響ありの受入基準ごとに、結び付いたテストを出す。テストが無い受入基準も、無いと分かるように出す
    let mut retests: Vec<String> = res.retests.iter().map(|t| format!("{}  {}（{}）", t.acceptance, t.test, t.file)).collect();
    retests.extend(res.untested().iter().map(|a| format!("{a}  （結び付いたテストがありません）")));
    retests.sort();
    section("再実行するテスト（影響ありの受入基準に結び付いたテスト）", &retests);
    section("影響あり（監視）", &res.monitoring);
    section("たどれない部分", &res.untraceable);
    // 見直し始める工程と、確認し直す工程成果物。起点の要素がある場所だけから決まる
    let rw = &res.rework;
    let head = match rw.step {
        Some(st) => format!("見直し始める工程：{}（{} の成果物から見直す）。要素ごとの工程", st.label(), st.bundle),
        None => "見直し始める工程：決まらない（起点に、工程 1〜4 の成果物の要素が無い）。要素ごとの工程".to_string(),
    };
    let per: Vec<String> = rw.elements.iter().map(|(e, st)| format!("{e}：{}", st.map_or("工程の成果物ではない".to_string(), |st| st.label()))).collect();
    section(&head, &per);
    let again: Vec<String> = rw.bundles.iter().map(|b| format!("{}（{}。{}）", b.bundle, b.kind, b.reason)).collect();
    section("確認し直す工程成果物", &again);
    for n in &res.non_claims {
        let _ = writeln!(io.stdout, "※ {n}");
    }
    EXIT_OK
}

fn first(xs: &[String]) -> &str {
    xs.first().map(String::as_str).unwrap_or("")
}

#[allow(dead_code)]
fn exists(p: &Path) -> bool {
    p.exists()
}

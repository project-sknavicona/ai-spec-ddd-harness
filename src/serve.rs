//! sdh explain のサーバー。ブラウザーで、最初のページ（仕様の全体像）の一覧から選んで、中身（本文）と解説の再生を見る。
//!
//! - 本文と一覧は、要求のたびに spec/ と台本を読み直して作る（直したら、ブラウザーを読み込み直せば映る）。
//! - 音声は、ブラウザーが求めたときに VOICEVOX で作り、`.sdh/explain/audio/` に取っておく（コミットしない）。
//!   起動したときにも、台本のある音声をまとめて作り始める。VOICEVOX が動いていなければ、voice::ensure が起動する。
//!   起動したコンテナは、まとめて作り終えたとき、または音声を IDLE の間作らなかったときに止める（人が動かしていた VOICEVOX は止めない）。
//! - すべてのアドレスで待ち受ける（LAN 内のほかの PC からも、指定なしで見られる。認証は無い）。
//!
//! 判定には関わらない。音声のために入力の外（VOICEVOX・コンテナの実行環境）を使うのは、ここと voice.rs だけ。

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use crate::show::{self, IndexRow, ScriptState, VoiceJob};
use crate::signoff;
use crate::spec;
use crate::util::join;
use crate::voice;

pub(crate) mod export;
pub mod portal;
pub use export::export;

/// サーバーの設定。
pub struct Config {
    pub root: PathBuf,
    /// sdh コマンドの版（審査・承認の状態を求めるのに使う）
    pub version: String,
    pub url: voice::Url,
    /// URL を指定されていない（コンテナの中からホストで動く VOICEVOX も探す）
    pub auto: bool,
    pub runtime: String,
    pub wait: Duration,
}

struct State {
    cfg: Config,
    /// VOICEVOX に届くか（届いたときは、その場所。届かなかったときは、時刻と理由。30 秒は試し直さない）
    vv: Mutex<Option<Result<voice::Url, (Instant, String)>>>,
    /// 音声の名前 → 作り方（台本を読んだときに覚える）
    jobs: Mutex<BTreeMap<String, VoiceJob>>,
    /// 音声を作るのは 1 つずつ。VOICEVOX を止めるのも、作っていないときだけ
    making: Mutex<()>,
    /// sdh コマンドが VOICEVOX のコンテナを起動したときの実行環境（使い終わったら止める）
    started: Mutex<Option<String>>,
    /// 最後に音声を作った時刻（しばらく作らなければ、起動したコンテナを止める）
    last_made: Mutex<Instant>,
    /// 記録（メインのスレッドが端末に書く。main が標準エラー出力を握っているので、ほかのスレッドからは書かない）
    log: mpsc::Sender<String>,
}

/// 台本と音声の置き場所。
fn explain_dir(root: &Path) -> PathBuf {
    join(root, show::EXPLAIN_DIR)
}

/// 待ち受けを始める（port から順に 10 個まで試す）。LAN 内のほかの PC からも見られるよう、すべてのアドレスで待ち受ける。
pub fn listen(port: u16) -> std::io::Result<TcpListener> {
    let mut last = None;
    for p in port..port.saturating_add(10) {
        match TcpListener::bind(("0.0.0.0", p)) {
            Ok(l) => return Ok(l),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("待ち受けられません")))
}

/// 要求に答え続ける（戻らない）。prefetch なら、台本のある音声をまとめて作り始める。記録は log に書く。
pub fn run(cfg: Config, l: TcpListener, prefetch: bool, log: &mut dyn Write) {
    let (tx, rx) = mpsc::channel();
    let st = Arc::new(State { cfg, vv: Mutex::new(None), jobs: Mutex::new(BTreeMap::new()), making: Mutex::new(()),
        started: Mutex::new(None),
        last_made: Mutex::new(Instant::now()),
        log: tx,
    });
    let st0 = Arc::clone(&st);
    std::thread::spawn(move || stop_when_idle(&st0));
    if prefetch {
        let st2 = Arc::clone(&st);
        std::thread::spawn(move || prefetch_all(&st2));
    }
    let st3 = Arc::clone(&st);
    std::thread::spawn(move || {
        for conn in l.incoming() {
            let Ok(conn) = conn else { continue };
            let st = Arc::clone(&st3);
            std::thread::spawn(move || {
                let _ = handle(&st, conn);
            });
        }
    });
    drop(st);
    for line in rx {
        let _ = writeln!(log, "{line}");
        let _ = log.flush();
    }
}

fn say(st: &State, msg: impl Into<String>) {
    let _ = st.log.send(msg.into());
}

/// VOICEVOX に届かなかったときの理由（届いた・まだ試していないときは None）。
fn vv_error(g: &Option<Result<voice::Url, (Instant, String)>>) -> Option<String> {
    match g {
        Some(Err((_, why))) => Some(why.clone()),
        _ => None,
    }
}

/// 書かれた行を、溜めずに 1 行ずつ記録（端末）に送る。VOICEVOX の起動のように長くかかる処理の途中経過やエラーを、その場で見せるため。
struct LogLines<'a> {
    st: &'a State,
    buf: Vec<u8>,
}

impl<'a> LogLines<'a> {
    fn new(st: &'a State) -> Self {
        LogLines { st, buf: Vec::new() }
    }
}

impl Write for LogLines<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(b);
        while let Some(i) = self.buf.iter().position(|&c| c == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=i).collect();
            say(self.st, String::from_utf8_lossy(&line[..i]).into_owned());
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if !self.buf.is_empty() {
            let rest = std::mem::take(&mut self.buf);
            say(self.st, String::from_utf8_lossy(&rest).into_owned());
        }
        Ok(())
    }
}

impl Drop for LogLines<'_> {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

/// VOICEVOX に届くようにする（届かなければ起動する）。
fn ensure_vv(st: &State) -> Result<voice::Url, String> {
    let mut g = st.vv.lock().unwrap_or_else(|e| e.into_inner());
    match &*g {
        Some(Ok(u)) => return Ok(u.clone()),
        Some(Err((at, why))) if at.elapsed() < Duration::from_secs(30) => return Err(why.clone()),
        _ => {}
    }
    // 起動を待つ間（最大で --wait の秒数と、イメージの取得の時間）も、途中経過をその場で出す
    let r = voice::ensure(&st.cfg.url, st.cfg.auto, &st.cfg.runtime, st.cfg.wait, &mut LogLines::new(st));
    match r {
        Ok(r) => {
            say(st, format!("VOICEVOX {}（{}）", r.version, r.url));
            if r.started.is_some() {
                *st.started.lock().unwrap_or_else(|e| e.into_inner()) = r.started;
            }
            *g = Some(Ok(r.url.clone()));
            Ok(r.url)
        }
        Err(e) => {
            say(st, format!("エラー：{e}"));
            *g = Some(Err((Instant::now(), e.clone())));
            Err(e)
        }
    }
}

/// 音声をしばらく作らないまま（IDLE）なら、sdh コマンドが起動した VOICEVOX を止める。
const IDLE: Duration = Duration::from_secs(60);

fn stop_when_idle(st: &State) {
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let idle = st.last_made.lock().unwrap_or_else(|e| e.into_inner()).elapsed() >= IDLE;
        if idle {
            let _g = st.making.lock().unwrap_or_else(|e| e.into_inner());
            stop_vv(st);
        }
    }
}

/// sdh コマンドが起動した VOICEVOX を止める（人が自分で動かしていた VOICEVOX は止めない）。音声を作っていないとき（making を握って）呼ぶ。
fn stop_vv(st: &State) {
    let Some(rt) = st.started.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    *st.vv.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if voice::stop(&rt) {
        say(st, "音声を作り終えたので、起動した VOICEVOX を停止しました（要るときは、また起動します）");
    } else {
        say(st, format!("起動した VOICEVOX を停止できませんでした（{rt} stop {}）", voice::CONTAINER));
    }
}

/// 音声を置くフォルダーの .gitignore（音声はコミットしない）。
fn ignore_audio(dir: &Path) {
    let p = dir.join(".gitignore");
    if !p.exists() {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(p, "# sdh が置く。台本（*.yaml）はコミットし、ローカルで作る音声は除外する\naudio/\n");
    }
}

fn remember(st: &State, jobs: &[VoiceJob]) {
    let mut m = st.jobs.lock().unwrap_or_else(|e| e.into_inner());
    for j in jobs {
        m.insert(j.audio.clone(), j.clone());
    }
}

fn prefetch_all(st: &State) {
    let s = match spec::load(&st.cfg.root) {
        Ok((s, _)) => s,
        Err(e) => {
            say(st, format!("エラー：仕様を読めないので、音声をまとめて作れません：{e}"));
            return;
        }
    };
    let mut jobs = vec![];
    for b in signoff::all_bundles(&s) {
        if let ScriptState::Ok(e) = show::script_state(&s, &b) {
            jobs.extend(show::voice_jobs(&e));
        }
    }
    remember(st, &jobs);
    let dir = explain_dir(&st.cfg.root);
    let missing: Vec<VoiceJob> = jobs.into_iter().filter(|j| !dir.join(&j.audio).is_file()).collect();
    if missing.is_empty() {
        return;
    }
    let _g = st.making.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(url) = ensure_vv(st) else { return };
    ignore_audio(&dir);
    say(st, format!("音声を {} 件作ります", missing.len()));
    let fail = voice::make_missing(&url, &missing, &dir, &mut LogLines::new(st));
    say(st, format!("音声を作り終えました（失敗 {fail} 件）"));
    stop_vv(st);
}

/// 審査・承認が済んだ工程の解説のページ（要判断事項の一覧からは外れるので、別のページで聞けるようにする）。台本が無ければ出さない。
fn listen_page(st: &State, s: &spec::Spec, bundle: &str) -> Option<String> {
    let done = !bundle.contains(':') && signoff::all_bundles(s).iter().any(|b| b == bundle) && signoff::evaluate(s, bundle, &st.cfg.version).status == signoff::VALID;
    if !done || !matches!(show::script_state(s, bundle), ScriptState::Ok(_)) {
        return None;
    }
    Some(show::with_notice(&bundle_page(st, bundle).1, "この工程の審査・承認は済んでいます。このページは、解説を聞くためのものです。"))
}

/// 要判断事項の一覧（全工程）。工程ごとの要判断事項の一覧を、前の工程から順に 1 つのページに並べる（変更要求の解説は別のページ）。
fn sheets_page(st: &State) -> (u16, String) {
    let s = match spec::load(&st.cfg.root) {
        Ok((s, _)) => s,
        Err(e) => return (200, error_page(&e.to_string())),
    };
    let sections: Vec<(String, String)> = signoff::all_bundles(&s).into_iter().filter(|b| !b.contains(':')).map(|b| {
        let (_, h) = bundle_page(st, &b);
        (b, h)
    }).collect();
    (200, show::combine_sheets(&s, &sections))
}

/// 設計判断の記録の ID：仕様にあるものと、仕様の文が挙げているもの（無いものは「ありません」のページになる）。
fn adr_ids(s: &spec::Spec) -> std::collections::BTreeSet<String> {
    let mut adrs: std::collections::BTreeSet<String> = s.decisions.iter().map(|d| d.value.id.clone()).collect();
    let re = regex::Regex::new(r"ADR-[0-9]+(?:-[A-Z][A-Z0-9]*)*").expect("正規表現");
    for d in s.features.iter().map(|d| d.path.clone()).chain(s.models.iter().map(|d| d.path.clone())).chain(s.flows.iter().map(|d| d.path.clone())) {
        if let Ok(t) = std::fs::read_to_string(s.root.join(&d)) {
            adrs.extend(re.find_iter(&t).map(|m| m.as_str().to_string()));
        }
    }
    adrs
}

/// 横断検索の対象にする、全部のページ（サーバーの場所と HTML）。要判断事項の一覧は全工程で 1 つのページを入れる。
fn all_pages(st: &State) -> Vec<(String, String)> {
    let s = match spec::load(&st.cfg.root) {
        Ok((s, _)) => s,
        Err(_) => return vec![],
    };
    let mut out = vec![("/".to_string(), portal::top_page(&s)), ("/st/".to_string(), portal::stories_page(&s)), ("/demo/".to_string(), portal::demo_page(&s)), ("/spec/".to_string(), index(st)), ("/j/".to_string(), sheets_page(st).1), ("/m/".to_string(), show::render_map(&s)), ("/v/".to_string(), show::render_visual(&st.cfg.root))];
    for b in signoff::all_bundles(&s) {
        let p = show::url_path(&b);
        if b.contains(':') {
            out.push((format!("/b/{p}"), bundle_page(st, &b).1));
        } else {
            out.push((format!("/s/{p}"), design_page(st, &b).1));
        }
        if let Ok(v) = show::build(&s, &b) {
            for (k, _) in show::detail_parts(&s, &v) {
                out.push((format!("/d/{p}/{}", show::url_path(&k)), detail_page(st, &b, &k).1));
            }
        }
        out.push((format!("/r/{p}"), raw_page(st, &b).1));
        out.push((format!("/c/{p}"), checks_page(st, &b).1));
    }
    for id in adr_ids(&s) {
        out.push((format!("/a/{id}"), show::render_adr(&s, &id)));
    }
    for story in &s.stories {
        let id = &story.value.id;
        out.push((format!("/st/{}", show::url_path(id)), portal::story_page(&s, &st.cfg.version, id).1));
    }
    out
}

/// 1 つの要求に答える。
fn handle(st: &State, mut c: TcpStream) -> std::io::Result<()> {
    let _ = c.set_read_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() < 16 * 1024 {
        let n = c.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let head = String::from_utf8_lossy(&buf);
    let mut parts = head.lines().next().unwrap_or("").split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if method != "GET" && method != "HEAD" {
        return respond(&mut c, 405, "text/plain; charset=utf-8", "GET だけを受け付けます".as_bytes());
    }
    let path = decode(target.split('?').next().unwrap_or(""));
    let loaded = || spec::load(&st.cfg.root).map(|x| x.0);
    let (code, ctype, body): (u16, &str, Vec<u8>) = if path == "/" {
        // 最初のページ：ストーリー・設計資料・デモ
        let html = match loaded() {
            Ok(s) => portal::top_page(&s),
            Err(e) => error_page(&e.to_string()),
        };
        (200, "text/html; charset=utf-8", html.into_bytes())
    } else if path == "/spec/" {
        // 設計資料：今までの「仕様の全体像」の一覧
        (200, "text/html; charset=utf-8", index(st).into_bytes())
    } else if path == "/st/" {
        let html = match loaded() {
            Ok(s) => portal::stories_page(&s),
            Err(e) => error_page(&e.to_string()),
        };
        (200, "text/html; charset=utf-8", html.into_bytes())
    } else if let Some(id) = path.strip_prefix("/st/") {
        let (code, html) = match loaded() {
            Ok(s) => portal::story_page(&s, &st.cfg.version, id),
            Err(e) => (200, error_page(&e.to_string())),
        };
        (code, "text/html; charset=utf-8", html.into_bytes())
    } else if path == "/demo/" {
        let html = match loaded() {
            Ok(s) => portal::demo_page(&s),
            Err(e) => error_page(&e.to_string()),
        };
        (200, "text/html; charset=utf-8", html.into_bytes())
    } else if let Some(rel) = path.strip_prefix("/demo/") {
        // sdh demo が作ったデモ（HTML・音声・画像）を、そのまま返す
        match portal::demo_file(&st.cfg.root, rel) {
            Some((ctype, b)) => return respond(&mut c, 200, ctype, if method == "HEAD" { &[] } else { &b }),
            None => (404, "text/plain; charset=utf-8", "ありません".as_bytes().to_vec()),
        }
    } else if path == "/j/" || path.strip_prefix("/b/").is_some_and(|b| !b.is_empty() && !b.contains(':') && !b.contains("%3A")) {
        // 要判断事項の一覧は全工程で 1 つ（工程ごとの要判断事項の一覧の場所も、ここを出す）
        let (code, html) = sheets_page(st);
        (code, "text/html; charset=utf-8", html.into_bytes())
    } else if let Some(b) = path.strip_prefix("/b/") {
        let (code, html) = bundle_page(st, b);
        (code, "text/html; charset=utf-8", html.into_bytes())
    } else if let Some(b) = path.strip_prefix("/e/") {
        let (code, html) = match loaded() {
            Ok(s) => listen_page(st, &s, b).map_or_else(|| (404, error_page("この工程の解説のページはありません（台本が無いか、審査・承認がまだです。要判断事項の一覧を見てください）")), |h| (200, h)),
            Err(e) => (200, error_page(&e.to_string())),
        };
        (code, "text/html; charset=utf-8", html.into_bytes())
    } else if let Some(b) = path.strip_prefix("/c/") {
        let (code, html) = checks_page(st, b);
        (code, "text/html; charset=utf-8", html.into_bytes())
    } else if let Some((b, part)) = path.strip_prefix("/d/").and_then(|x| x.rsplit_once('/')) {
        let (code, html) = detail_page(st, b, part);
        (code, "text/html; charset=utf-8", html.into_bytes())
    } else if let Some(id) = path.strip_prefix("/a/") {
        let html = match spec::load(&st.cfg.root) {
            Ok((s, _)) => show::render_adr(&s, id),
            Err(e) => error_page(&e.to_string()),
        };
        (200, "text/html; charset=utf-8", html.into_bytes())
    } else if path == "/search.js" {
        // 横断検索の索引（検索の欄に初めて入ったときに読む）
        let mut es = vec![];
        for (u, h) in all_pages(st) {
            es.extend(show::search_entries(u.trim_start_matches('/'), &h));
        }
        (200, "text/javascript; charset=utf-8", show::search_index_js(&es).into_bytes())
    } else if path == "/m/" {
        let html = match spec::load(&st.cfg.root) {
            Ok((s, _)) => show::render_map(&s),
            Err(e) => error_page(&e.to_string()),
        };
        (200, "text/html; charset=utf-8", html.into_bytes())
    } else if path == "/v/" {
        (200, "text/html; charset=utf-8", show::render_visual(&st.cfg.root).into_bytes())
    } else if let Some(b) = path.strip_prefix("/s/") {
        let (code, html) = design_page(st, b);
        (code, "text/html; charset=utf-8", html.into_bytes())
    } else if let Some(b) = path.strip_prefix("/r/") {
        let (code, html) = raw_page(st, b);
        (code, "text/html; charset=utf-8", html.into_bytes())
    } else if let Some(name) = path.strip_prefix("/audio/") {
        match audio(st, name) {
            Ok(wav) => (200, "audio/wav", wav),
            Err((code, why)) => {
                // ブラウザーは音声の失敗を字幕だけで進めて隠すので、理由は必ず端末に出す
                say(st, format!("エラー：音声 {name} を返せません（{code}）：{why}"));
                (code, "text/plain; charset=utf-8", why.into_bytes())
            }
        }
    } else if let Some(rest) = path.strip_prefix("/img/") {
        match image(st, rest) {
            Some((ctype, b)) => (200, ctype, b),
            None => (404, "text/plain; charset=utf-8", "ありません".as_bytes().to_vec()),
        }
    } else {
        (404, "text/plain; charset=utf-8", "ありません".as_bytes().to_vec())
    };
    // 図の読み上げの音声を、求められたときに VOICEVOX で作れるよう覚えておく。工程ごとの要判断事項の一覧へのリンクは、要判断事項の一覧（全工程）の中へ向ける
    let body = if ctype.starts_with("text/html")
        && let Ok(h) = std::str::from_utf8(&body)
    {
        remember(st, &show::fig_jobs(h));
        match spec::load(&st.cfg.root) {
            // 資料の中の ID に、それが何かを短く説明するツールチップを付ける
            Ok((s, _)) => portal::decorate(&show::id_tips(&s, &show::sheet_links(h, &signoff::all_bundles(&s)))).into_bytes(),
            Err(_) => body,
        }
    } else {
        body
    };
    respond(&mut c, code, ctype, if method == "HEAD" { &[] } else { &body })
}

fn respond(c: &mut TcpStream, code: u16, ctype: &str, body: &[u8]) -> std::io::Result<()> {
    let reason = match code {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        503 => "Service Unavailable",
        _ => "Error",
    };
    let head = format!("HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len());
    c.write_all(head.as_bytes())?;
    c.write_all(body)?;
    c.flush()
}

/// URL のパスの %XX を戻す。
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn error_page(msg: &str) -> String {
    format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><title>sdh explain</title></head><body><p><a href=\"/\">← 仕様の全体像</a></p><p>{}</p></body></html>",
        show::html_escape(msg)
    )
}

fn index(st: &State) -> String {
    let s = match spec::load(&st.cfg.root) {
        Ok((s, _)) => s,
        Err(e) => return error_page(&e.to_string()),
    };
    let dir = explain_dir(&st.cfg.root);
    // 審査・承認を AI の合議に任せているか（sdh status と同じ見方）
    let delegated = signoff::active_delegation(&s).is_some();
    let rows: Vec<IndexRow> = signoff::all_bundles(&s)
        .into_iter()
        .map(|b| {
            let ev = signoff::evaluate(&s, &b, &st.cfg.version);
            let mut seconds = None;
            let (script, bad) = match show::script_state(&s, &b) {
                ScriptState::None => ("なし".to_string(), false),
                ScriptState::Ok(e) => {
                    seconds = Some(script_seconds(&dir, &e));
                    ("あり".to_string(), false)
                }
                ScriptState::Problems(ps) if ps.iter().any(|p| p.starts_with("台本が古い")) => ("古い（書き直しが要る）".to_string(), true),
                ScriptState::Problems(_) => ("問題あり".to_string(), true),
            };
            let view = show::build(&s, &b).ok();
            let checks = view.as_ref().and_then(|v| if v.no_rules { None } else { Some(v.questions.len()) });
            // 要判断事項の一覧の字数と、前回の記録から変わった要素の数
            // 字数は、開いたときのページ（解説の再生の部分も含む）と同じに数える
            let ex = match show::script_state(&s, &b) {
                ScriptState::Ok(e) => Some(e),
                _ => None,
            };
            let sheet = view.as_ref().and_then(|v| show::render_with_base(&s, v, ex.as_ref().map(|e| e.base.as_str()).unwrap_or(""), ex.as_ref()).ok());
            let chars = sheet.as_ref().map(|r| r.chars);
            // 畳みを開いたときに増える字数を、同じ HTML の上で数えて、表示の字数に足す
            let chars_all = sheet.as_ref().and_then(|r| {
                let extra = show::text_len_all(&r.html).saturating_sub(show::text_len(&r.html));
                (extra > 0).then_some(r.chars + extra)
            });
            let changed = sheet.as_ref().and_then(|r| r.changes).map_or(0, |(a, c, d)| a + c + d);
            let how = signoff::kind_text(&ev.kind);
            let who = if ev.kind == signoff::KIND_EXAMINATION { "書いた人がしてよい" } else { "書いた人以外がする" };
            let prev = signoff::previous_bundle(&b);
            let prev_ok = prev.is_empty() || signoff::evaluate(&s, &prev, &st.cfg.version).status == signoff::VALID;
            let next = match ev.status.as_str() {
                signoff::VALID => "なし".to_string(),
                _ if !prev_ok => format!("前の工程（{}）が有効になるのを待つ（担当が別の人なら、その人に先に頼む）。右の「決めること」は、今から読んでよい", show::bundle_name(&prev)),
                _ if delegated => format!("AI の合議で{how}する（人が AI に任せている。人がすることは無い）"),
                signoff::STALE if changed > 0 => format!("要判断事項の一覧の「前回から変わったもの」{changed} 件を確認して、{how}し直す（{who}）"),
                signoff::STALE => format!("右の「決めること」を読んで、{how}し直す（{who}）"),
                _ => format!("右の「決めること」を読んで{how}する（{who}）"),
            };
            // 済んだ工程は、要判断事項の一覧から項目を外すので、決めることの数・字数を出さない（解説は別のページで聞ける）
            let done = ev.status == signoff::VALID && !b.contains(':');
            // 承認が済んだ変更要求も、決めることは残っていない
            let checks = if ev.status == signoff::VALID { None } else { checks };
            let (checks, chars, chars_all) = if done { (None, None, None) } else { (checks, chars, chars_all) };
            IndexRow { how: how.to_string(), status: ev.status.clone(), bundle: b, script, script_bad: bad, checks, changed, seconds, chars, chars_all, next }
        })
        .collect();
    show::index_page(&rows, &index_info(&st.cfg.root, &s))
}

/// どの仕様のいつの姿か（案件の名前・コミット・枝・作った日時）。git が無ければ、分かるものだけ。
fn index_info(root: &Path, s: &spec::Spec) -> show::IndexInfo {
    let git = |args: &[&str]| crate::gitx::run(root, args).unwrap_or_default().trim().to_string();
    // 案件の名前は、context-map.yaml の name（書かれていなければ出さない。フォルダーやリポジトリの名前は使わない）
    let project = show::system_name(s).unwrap_or_default();
    let commit: String = git(&["rev-parse", "HEAD"]).chars().take(12).collect();
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]);
    let dirty = !git(&["status", "--porcelain", "--", "spec"]).is_empty();
    let contexts = s.context_map.as_ref().map(|m| m.value.contexts.iter().map(|c| if c.title.is_empty() { c.name.clone() } else { c.title.clone() }).collect()).unwrap_or_default();
    let mut features: Vec<(String, String)> = s.features.iter().map(|f| (f.value.id.clone(), f.value.title.clone())).collect();
    features.sort();
    let purpose = s.context_map.as_ref().map(|m| m.value.purpose.trim().to_string()).unwrap_or_default();
    let overview = show::system_overview(s);
    let why = show::why_box(s, true);
    show::IndexInfo { tested: crate::attest::find_receipt(root, &|a: &[&str]| crate::gitx::run(root, a)).is_ok(), project, at: crate::util::now_rfc3339(), commit, branch: if branch == "HEAD" { String::new() } else { branch }, dirty, contexts, features, purpose, why, overview }
}

/// 解説を聞き終えるまでのおよその秒数。作ってある音声は長さを読み、無いものは字幕の長さから見積もる（再生の仕組みと同じ見積もり）。
fn script_seconds(dir: &Path, e: &show::Explain) -> f64 {
    e.steps
        .iter()
        .map(|st| {
            // 長さは、WAV の先頭（fmt と data の見出し）だけで分かる
            let made = if st.audio.is_empty() {
                None
            } else {
                std::fs::File::open(dir.join(&st.audio)).ok().and_then(|f| {
                    let mut head = Vec::with_capacity(4096);
                    std::io::Read::take(f, 4096).read_to_end(&mut head).ok()?;
                    wav_seconds(&head)
                })
            };
            made.unwrap_or_else(|| (st.text.chars().count() as f64 * 0.13).max(2.5)) + 0.35
        })
        .sum()
}

/// WAV の長さ（秒）。fmt の 1 秒あたりのバイト数と、data の大きさから求める。
pub(crate) fn wav_seconds(b: &[u8]) -> Option<f64> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let (mut i, mut rate, mut data) = (12usize, 0u32, 0u32);
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let size = u32::from_le_bytes(b[i + 4..i + 8].try_into().ok()?);
        if id == b"fmt " && i + 20 <= b.len() {
            rate = u32::from_le_bytes(b[i + 16..i + 20].try_into().ok()?);
        } else if id == b"data" {
            data = size;
            break;
        }
        i += 8 + size as usize + (size as usize & 1);
    }
    (rate > 0 && data > 0).then(|| data as f64 / rate as f64)
}

/// 隣のページへのリンクの文字。どの工程成果物のページかが分かるよう、工程成果物の名前を前に付ける（例「戦略設計の要チェック項目」）。
fn page_label(bundle: &str, page: &str) -> String {
    format!("{}{page}", show::with_no(&show::bundle_name(bundle)))
}

/// 要チェック項目のページ。
fn checks_page(st: &State, bundle: &str) -> (u16, String) {
    let s = match spec::load(&st.cfg.root) {
        Ok((s, _)) => s,
        Err(e) => return (200, error_page(&e.to_string())),
    };
    match show::build(&s, bundle) {
        Ok(v) => {
            let html = show::checks_page(&s, &v);
            let links = format!("<a href=\"/\">← 仕様の全体像</a>　<a href=\"/b/{}\">{} →</a>", show::url_path(bundle), show::html_escape(&page_label(bundle, "要判断事項と要約")));
            (200, show::with_notice(&html, &links))
        }
        Err(e) => (404, error_page(&e)),
    }
}

/// 詳細のページ（工程成果物の全文の一部。機能仕様は 1 つずつ、前の工程の再掲は別のページ）。
fn detail_page(st: &State, bundle: &str, part: &str) -> (u16, String) {
    let s = match spec::load(&st.cfg.root) {
        Ok((s, _)) => s,
        Err(e) => return (200, error_page(&e.to_string())),
    };
    let v = match show::build(&s, bundle) {
        Ok(v) => v,
        Err(e) => return (404, error_page(&e)),
    };
    // 部分を指さない全文の入口（/d/<工程>/）は、最初の部分を出す
    let first = show::detail_parts(&s, &v).first().map(|(k, _)| k.clone()).unwrap_or_default();
    let part = if part.is_empty() { first.as_str() } else { part };
    if part != "*" && !show::detail_parts(&s, &v).iter().any(|(k, _)| k == part) {
        return (404, error_page(&format!("{bundle} に、詳細 {part} はありません")));
    }
    let base = match show::script_state(&s, bundle) {
        ScriptState::Ok(e) => e.base,
        _ => String::new(),
    };
    match show::render_detail_with_base(&s, &v, part, &base) {
        Ok(r) => (200, r.html),
        Err(e) => (200, error_page(&e)),
    }
}

/// 概要（決まっていること）のページ。
fn design_page(st: &State, bundle: &str) -> (u16, String) {
    let s = match spec::load(&st.cfg.root) {
        Ok((s, _)) => s,
        Err(e) => return (200, error_page(&e.to_string())),
    };
    match show::build(&s, bundle) {
        Ok(v) => (200, show::render_design(&s, &v)),
        Err(e) => (404, error_page(&e)),
    }
}

/// 原文のページ。
fn raw_page(st: &State, bundle: &str) -> (u16, String) {
    let s = match spec::load(&st.cfg.root) {
        Ok((s, _)) => s,
        Err(e) => return (200, error_page(&e.to_string())),
    };
    match show::build(&s, bundle) {
        Ok(v) => (200, show::render_raw(&v)),
        Err(e) => (404, error_page(&e)),
    }
}

fn bundle_page(st: &State, bundle: &str) -> (u16, String) {
    let s = match spec::load(&st.cfg.root) {
        Ok((s, _)) => s,
        Err(e) => return (200, error_page(&e.to_string())),
    };
    let v = match show::build(&s, bundle) {
        Ok(v) => v,
        Err(e) => return (404, error_page(&e)),
    };
    // 要チェック項目のページは、要判断事項の一覧の「決めること」と同じ中身なので、ここからは案内しない
    let back = &"<a href=\"/\">← 仕様の全体像</a>".to_string();
    match show::script_state(&s, bundle) {
        ScriptState::None => {
            let html = match show::render_with_base(&s, &v, "", None) {
                Ok(r) => r.html,
                Err(err) => return (200, error_page(&err)),
            };
            (200, show::with_notice(&html, &format!("{back}　{}の解説の台本は、まだありません（AI に /sdh:sdh-run で頼むと書きます）。", show::html_escape(&show::bundle_name(bundle)))))
        }
        ScriptState::Problems(ps) => {
            let html = match show::render_with_base(&s, &v, "", None) {
                Ok(r) => r.html,
                Err(err) => return (200, error_page(&err)),
            };
            let list: String = ps.iter().map(|p| format!("<li>{}</li>", show::html_escape(p))).collect();
            (200, show::with_notice(&html, &format!("{back}　解説の台本に問題があるので、解説は再生できません（AI に /sdh:sdh-run で直すよう頼む）：<ul>{list}</ul>")))
        }
        ScriptState::Ok(e) => {
            let jobs = show::voice_jobs(&e);
            remember(st, &jobs);
            let html = match show::render_with_base(&s, &v, &e.base, Some(&e)) {
                Ok(r) => r.html,
                Err(err) => return (200, error_page(&err)),
            };
            let mut note = back.to_string();
            if !jobs.is_empty() {
                // VOICEVOX の起動を待っている間（ロックを握られている間）も、ページは待たせずに返す
                let why = match st.vv.try_lock() {
                    Ok(g) => vv_error(&g),
                    Err(std::sync::TryLockError::Poisoned(p)) => vv_error(&p.into_inner()),
                    Err(std::sync::TryLockError::WouldBlock) => {
                        note.push_str("　VOICEVOX を準備しています。音声は準備ができてから流れます（準備が終わるまでのセリフは、字幕だけで進むことがあります）。");
                        None
                    }
                };
                if let Some(why) = why {
                    note.push_str(&format!("　音声を作れないので、字幕だけで進みます：{}", show::html_escape(&why)));
                }
            }
            (200, show::with_notice(&html, &note))
        }
    }
}

/// 音声を返す（無ければ作る）。
fn audio(st: &State, name: &str) -> Result<Vec<u8>, (u16, String)> {
    let ok = name.len() == 20 && name.ends_with(".wav") && name[..16].bytes().all(|b| b.is_ascii_hexdigit());
    if !ok {
        return Err((404, "ありません".into()));
    }
    let dir = explain_dir(&st.cfg.root);
    let rel = format!("audio/{name}");
    let path = dir.join(&rel);
    if let Ok(b) = std::fs::read(&path) {
        return Ok(b);
    }
    let job = st.jobs.lock().unwrap_or_else(|e| e.into_inner()).get(&rel).cloned();
    let Some(job) = job else { return Err((404, "台本にない音声です（ページを読み込み直してください）".into())) };
    let _g = st.making.lock().unwrap_or_else(|e| e.into_inner());
    if !path.is_file() {
        let url = ensure_vv(st).map_err(|e| (503, e))?;
        ignore_audio(&dir);
        let made = voice::make_one(&url, &job, &dir);
        *st.last_made.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
        made.map_err(|e| (503, e))?;
    }
    std::fs::read(&path).map_err(|e| (503, e.to_string()))
}

/// 立ち絵の画像を返す（`/img/<工程成果物>/<話す人>`）。台本の voices の image に書いたものだけ。
fn image(st: &State, rest: &str) -> Option<(&'static str, Vec<u8>)> {
    let (bundle, who) = rest.rsplit_once('/')?;
    let s = spec::load(&st.cfg.root).ok()?.0;
    let show::ScriptState::Ok(e) = show::script_state(&s, bundle) else { return None };
    let img = &e.voices.get(who)?.image;
    if img.is_empty() {
        return None;
    }
    if let Some(svg) = show::mascot(img) {
        return Some(("image/svg+xml", svg.as_bytes().to_vec()));
    }
    let ctype = match img.rsplit('.').next()?.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        _ => return None,
    };
    std::fs::read(join(&st.cfg.root, img)).ok().map(|b| (ctype, b))
}

#[cfg(test)]
mod tests {
    /// 隣のページへのリンクは、どの工程成果物のページかが分かるよう、名前を前に付ける。
    #[test]
    fn page_label_names_the_bundle() {
        assert_eq!(super::page_label("strategy", "要チェック項目"), "戦略設計の要チェック項目");
        assert_eq!(super::page_label("feature:FEAT-0001", "全体解説"), "機能仕様 FEAT-0001 の全体解説");
    }

    use super::decode;

    #[test]
    fn decodes_paths() {
        assert_eq!(decode("/b/feature%3AFEAT-0001"), "/b/feature:FEAT-0001");
        assert_eq!(decode("/b/%E3%81%82"), "/b/あ");
        assert_eq!(decode("/x%2"), "/x%2");
    }

    #[cfg(unix)]
    #[test]
    fn stops_only_the_voicevox_it_started() {
        use super::*;
        let (tx, rx) = mpsc::channel();
        let cfg = Config { root: PathBuf::from("."), version: String::new(), url: voice::Url::parse("http://127.0.0.1:1").unwrap(), auto: false, runtime: String::new(), wait: Duration::from_secs(1) };
        let st = State { cfg, vv: Mutex::new(Some(Ok(voice::Url::parse("http://127.0.0.1:1").unwrap()))), jobs: Mutex::new(BTreeMap::new()), making: Mutex::new(()), started: Mutex::new(None), last_made: Mutex::new(Instant::now()), log: tx };
        // 人が動かしていた VOICEVOX（起動していない）は止めない
        stop_vv(&st);
        assert!(st.vv.lock().unwrap().is_some());
        assert!(rx.try_recv().is_err());
        // 起動したものは止める（実行環境の代わりに true を使う。true stop sdh-voicevox は成功する）。次に要るときは届くかを確かめ直す
        *st.started.lock().unwrap() = Some("true".into());
        stop_vv(&st);
        assert!(st.started.lock().unwrap().is_none());
        assert!(st.vv.lock().unwrap().is_none());
        assert!(rx.try_recv().unwrap().contains("停止しました"));
    }

    fn state(runtime: &str) -> (super::State, std::sync::mpsc::Receiver<String>) {
        use super::*;
        let (tx, rx) = mpsc::channel();
        let cfg = Config { root: PathBuf::from("."), version: String::new(), url: voice::Url::parse("http://127.0.0.1:1").unwrap(), auto: false, runtime: runtime.into(), wait: Duration::from_secs(1) };
        (State { cfg, vv: Mutex::new(None), jobs: Mutex::new(BTreeMap::new()), making: Mutex::new(()), started: Mutex::new(None), last_made: Mutex::new(Instant::now()), log: tx }, rx)
    }

    #[test]
    fn log_lines_sends_each_line_at_once() {
        use std::io::Write;
        let (st, rx) = state("");
        let mut w = super::LogLines::new(&st);
        write!(w, "一行目\n二行").unwrap();
        // 改行まで書いた行は、溜めずにすぐ送る
        assert_eq!(rx.try_recv().unwrap(), "一行目");
        assert!(rx.try_recv().is_err());
        // 改行の無い残りは、終わるときに送る
        drop(w);
        assert_eq!(rx.try_recv().unwrap(), "二行");
    }

    #[cfg(unix)]
    #[test]
    fn ensure_vv_reports_progress_and_error_to_log() {
        // 実行環境の代わりに false を使う（start も run も失敗する）
        let (st, rx) = state("false");
        assert!(super::ensure_vv(&st).is_err());
        let lines: Vec<String> = rx.try_iter().collect();
        assert!(lines.iter().any(|l| l.contains("false で起動します")), "{lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("エラー：")), "{lines:?}");
    }
}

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

mod export;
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
        say(st, "音声を作り終えたので、起動した VOICEVOX を止めました（要るときは、また起動します）");
    } else {
        say(st, format!("起動した VOICEVOX を止められませんでした（{rt} stop {}）", voice::CONTAINER));
    }
}

/// 音声を置くフォルダーの .gitignore（音声はコミットしない）。
fn ignore_audio(dir: &Path) {
    let p = dir.join(".gitignore");
    if !p.exists() {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(p, "# sdh が置く。台本（*.yaml）はコミットし、手元で作る音声は外す\naudio/\n");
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
    let (code, ctype, body): (u16, &str, Vec<u8>) = if path == "/" {
        (200, "text/html; charset=utf-8", index(st).into_bytes())
    } else if let Some(b) = path.strip_prefix("/b/") {
        let (code, html) = bundle_page(st, b);
        (code, "text/html; charset=utf-8", html.into_bytes())
    } else if let Some(b) = path.strip_prefix("/c/") {
        let (code, html) = checks_page(st, b);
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
    let rows: Vec<IndexRow> = signoff::all_bundles(&s)
        .into_iter()
        .map(|b| {
            let ev = signoff::evaluate(&s, &b, &st.cfg.version);
            let label = match ev.status.as_str() {
                signoff::VALID => "有効",
                signoff::STALE => "失効",
                _ => "まだ",
            };
            let (script, bad) = match show::script_state(&s, &b) {
                ScriptState::None => ("なし".to_string(), false),
                ScriptState::Ok(_) => ("あり".to_string(), false),
                ScriptState::Problems(ps) if ps.iter().any(|p| p.starts_with("台本が古い")) => ("古い（書き直しが要る）".to_string(), true),
                ScriptState::Problems(_) => ("問題あり".to_string(), true),
            };
            let checks = show::build(&s, &b).ok().and_then(|v| if v.no_rules { None } else { Some(v.questions.len()) });
            IndexRow { signoff: format!("{}：{label}", signoff::kind_text(&ev.kind)), bundle: b, script, script_bad: bad, checks }
        })
        .collect();
    show::index_page(&rows)
}

/// 隣のページへのリンクの文字。どの工程成果物のページかが分かるよう、工程成果物の名前を前に付ける（例「戦略設計の要チェック項目」）。
fn page_label(bundle: &str, page: &str) -> String {
    let name = show::bundle_name(bundle);
    // 名前が ID で終わる（例「機能仕様 FEAT-0001」）ときは、ID と「の」の間を空ける
    let sep = if name.chars().last().is_some_and(|c| c.is_ascii_alphanumeric()) { " " } else { "" };
    format!("{name}{sep}の{page}")
}

/// 要チェック項目のページ。
fn checks_page(st: &State, bundle: &str) -> (u16, String) {
    let s = match spec::load(&st.cfg.root) {
        Ok((s, _)) => s,
        Err(e) => return (200, error_page(&e.to_string())),
    };
    match show::build(&s, bundle) {
        Ok(v) => {
            let html = show::checks_page(&v);
            let links = format!("<a href=\"/\">← 仕様の全体像</a>　<a href=\"/b/{}\">{} →</a>", show::url_path(bundle), show::html_escape(&page_label(bundle, "全体解説")));
            (200, show::with_notice(&html, &links))
        }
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
    let back = &format!("<a href=\"/\">← 仕様の全体像</a>　<a href=\"/c/{}\">{} →</a>", show::url_path(bundle), show::html_escape(&page_label(bundle, "要チェック項目")));
    match show::script_state(&s, bundle) {
        ScriptState::None => {
            let html = show::render(&s, &v, None).html;
            (200, show::with_notice(&html, &format!("{back}　{}の解説の台本は、まだありません（AI に /sdh:sdh-run で頼むと書きます）。", show::html_escape(&show::bundle_name(bundle)))))
        }
        ScriptState::Problems(ps) => {
            let html = show::render(&s, &v, None).html;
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
        assert!(rx.try_recv().unwrap().contains("止めました"));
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

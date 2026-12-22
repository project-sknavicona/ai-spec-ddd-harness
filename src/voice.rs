//! 解説の音声を、VOICEVOX ENGINE で作る（sdh explain のサーバーと --kana が使う）。
//!
//! 判定・要チェック項目・本文の HTML には関わらない（音声は理解の助けで、判断の対象ではない）。
//! そのため、sdh の中でここだけが、入力の外にあるもの（VOICEVOX とコンテナの実行環境）を使う。
//!   - VOICEVOX は同梱しない。指定の URL（既定は localhost）の VOICEVOX ENGINE に、HTTP で文を送る。
//!   - URL を指定されていなければ、この PC（127.0.0.1）に加えて、コンテナの中からホストを指す名前
//!     （host.containers.internal・host.docker.internal）も探す。開発コンテナの中からでも、指定せずに届くように。
//!   - 届かず、URL がこの PC（127.0.0.1・localhost）なら、公式のコンテナのイメージ（Docker Hub の
//!     voicevox/voicevox_engine）を、利用者の docker・podman・nerdctl で起動する。ポートは 127.0.0.1 だけで開く
//!     （sdh がコンテナの中で動いているときは、ホストを指す名前で届くよう、全体で開く）。
//!   - 実行環境のコマンドは時間を区切って動かし、返らなければエラーにする（黙って待ち続けない）。
//!   - HTTP は標準ライブラリだけで話す（HTTP/1.1、1 回ごとに接続を切る）。
//!
//! 声の利用規約（使う声・クレジット）は NOTICE.md と skill の sdh-explain を見る。

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::show::VoiceJob;

mod local;

/// Ready.started で、コンテナでなく、この PC に入れた VOICEVOX ENGINE を動かしたことを表す。
pub const LOCAL: &str = "local";

/// 起動するイメージ（版を固定する）。
pub const IMAGE: &str = "voicevox/voicevox_engine:cpu-0.26.1";
/// sdh コマンドが起動したコンテナの名前。止めるのはこの名前のものだけ。
pub const CONTAINER: &str = "sdh-voicevox";
/// 既定の URL。
pub const DEFAULT_URL: &str = "http://127.0.0.1:50021";
/// 試す実行環境の順。podman を docker より先にする（podman の docker 互換の窓口を docker コマンドで使うと、
/// ポートの設定に失敗して返らないことがあるため。podman-remote は、開発コンテナの中からホストの podman を使うもの）。
const RUNTIMES: [&str; 4] = ["podman", "podman-remote", "docker", "nerdctl"];

/// VOICEVOX ENGINE の場所。
#[derive(Debug, Clone, PartialEq)]
pub struct Url {
    pub host: String,
    pub port: u16,
    /// パスの前置き（末尾の / は無し。無ければ空）
    pub base: String,
}

impl Url {
    /// `http://host[:port][/path]` を読む。https は扱わない。
    pub fn parse(s: &str) -> Result<Url, String> {
        let rest = s.strip_prefix("http://").ok_or_else(|| format!("URL は http:// で始めてください：{s}"))?;
        let (hp, base) = match rest.find('/') {
            Some(i) => (&rest[..i], rest[i..].trim_end_matches('/')),
            None => (rest, ""),
        };
        // [::1]:50021 のような IPv6 は、] の後ろだけをポートとして見る
        let split = match hp.rfind(']') {
            Some(i) => hp[i..].rfind(':').map(|j| i + j),
            None => hp.rfind(':'),
        };
        let (host, port) = match split {
            Some(i) => (&hp[..i], hp[i + 1..].parse::<u16>().map_err(|_| format!("ポートが読めません：{s}"))?),
            None => (hp, 80),
        };
        let host = host.trim_start_matches('[').trim_end_matches(']');
        if host.is_empty() {
            return Err(format!("ホストがありません：{s}"));
        }
        Ok(Url { host: host.to_string(), port, base: base.to_string() })
    }

    /// この PC か（コンテナを起動してよいか）。
    pub fn is_local(&self) -> bool {
        matches!(self.host.as_str(), "127.0.0.1" | "localhost" | "::1")
    }
}

impl std::fmt::Display for Url {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.host.contains(':') {
            write!(f, "http://[{}]:{}{}", self.host, self.port, self.base)
        } else {
            write!(f, "http://{}:{}{}", self.host, self.port, self.base)
        }
    }
}

/// HTTP の応答。
struct Response {
    status: u16,
    body: Vec<u8>,
}

/// 1 回の HTTP の要求。
fn request(u: &Url, method: &str, path: &str, body: &[u8], timeout: Duration) -> Result<Response, String> {
    let addrs: Vec<_> = (u.host.as_str(), u.port).to_socket_addrs().map_err(|e| format!("{u} の名前を引けません：{e}"))?.collect();
    let mut last = String::from("宛先がありません");
    let mut stream = None;
    for a in addrs {
        match TcpStream::connect_timeout(&a, Duration::from_secs(5)) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last = e.to_string(),
        }
    }
    let mut s = stream.ok_or_else(|| format!("{u} に届きません：{last}"))?;
    let _ = s.set_read_timeout(Some(timeout));
    let _ = s.set_write_timeout(Some(timeout));
    let host = if u.host.contains(':') { format!("[{}]", u.host) } else { u.host.clone() };
    let head = format!(
        "{method} {}{path} HTTP/1.1\r\nHost: {host}:{}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        u.base,
        u.port,
        body.len()
    );
    s.write_all(head.as_bytes()).and_then(|_| s.write_all(body)).map_err(|e| format!("{u} に送れません：{e}"))?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(|e| format!("{u} から受け取れません：{e}"))?;
    parse_response(&raw)
}

/// HTTP の応答を読む（Content-Length と chunked に対応）。
fn parse_response(raw: &[u8]) -> Result<Response, String> {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or("応答の形が違います（見出しの終わりがない）")?;
    let head = String::from_utf8_lossy(&raw[..end]);
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .ok_or("応答の形が違います（状態の行が読めない）")?;
    let mut chunked = false;
    let mut length = None;
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            if k == "transfer-encoding" && v.to_ascii_lowercase().contains("chunked") {
                chunked = true;
            } else if k == "content-length" {
                length = v.parse::<usize>().ok();
            }
        }
    }
    let rest = &raw[end + 4..];
    let body = if chunked {
        dechunk(rest)?
    } else if let Some(n) = length {
        rest.get(..n).ok_or("応答が途中で切れています")?.to_vec()
    } else {
        rest.to_vec()
    };
    Ok(Response { status, body })
}

fn dechunk(mut b: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    loop {
        let i = b.windows(2).position(|w| w == b"\r\n").ok_or("chunked の形が違います")?;
        let size_s = String::from_utf8_lossy(&b[..i]);
        let size = usize::from_str_radix(size_s.split(';').next().unwrap_or("").trim(), 16).map_err(|_| "chunked の大きさが読めません")?;
        b = &b[i + 2..];
        if size == 0 {
            return Ok(out);
        }
        out.extend_from_slice(b.get(..size).ok_or("chunked が途中で切れています")?);
        b = b.get(size + 2..).ok_or("chunked が途中で切れています")?;
    }
}

/// URL の問い合わせ部分に入れる形にする。
fn encode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

/// VOICEVOX の版。届かなければ None。
pub fn version(u: &Url) -> Option<String> {
    let r = request(u, "GET", "/version", b"", Duration::from_secs(5)).ok()?;
    (r.status == 200).then(|| String::from_utf8_lossy(&r.body).trim().trim_matches('"').to_string())
}

/// 読み上げの設定（audio_query）を作る。
pub fn audio_query(u: &Url, speaker: &str, text: &str) -> Result<String, String> {
    let r = request(u, "POST", &format!("/audio_query?speaker={}&text={}", encode(speaker), encode(text)), b"", Duration::from_secs(30))?;
    if r.status != 200 {
        return Err(format!("audio_query が {} を返しました：{}", r.status, String::from_utf8_lossy(&r.body)));
    }
    String::from_utf8(r.body).map_err(|_| "audio_query の応答が UTF-8 ではありません".to_string())
}

/// 音声（wav）を作る。
pub fn synthesis(u: &Url, speaker: &str, query: &str) -> Result<Vec<u8>, String> {
    let r = request(u, "POST", &format!("/synthesis?speaker={}", encode(speaker)), query.as_bytes(), Duration::from_secs(120))?;
    if r.status != 200 {
        return Err(format!("synthesis が {} を返しました：{}", r.status, String::from_utf8_lossy(&r.body)));
    }
    Ok(r.body)
}

/// 音声の標本化の周波数（Hz）。VOICEVOX の既定（24000）より下げて、音声のファイルを小さくする（声なら聞き分けに困らない）。
pub const SAMPLING_RATE: u32 = 16000;

/// 読み上げの設定の、出力の標本化の周波数を変える。
pub fn set_sampling_rate(query: &str, rate: u32) -> String {
    let re = regex::Regex::new(r#""outputSamplingRate"\s*:\s*[0-9]+"#).expect("正規表現");
    re.replace(query, format!("\"outputSamplingRate\":{rate}").as_str()).into_owned()
}

/// 読み上げの設定の速さを変える。
pub fn set_speed(query: &str, speed: f64) -> String {
    let re = regex::Regex::new(r#""speedScale"\s*:\s*[-+0-9.eE]+"#).expect("正規表現");
    re.replace(query, format!("\"speedScale\":{speed}").as_str()).into_owned()
}

// ---- 気分（読み上げの感情と抑揚） ----

/// 気分の印と、その使いどころ（台本の mood に書く。省くと normal）。
pub const MOODS: &[(&str, &str)] = &[
    ("normal", "ふつうに説明する"),
    ("bright", "明るく・うれしく（できたこと、良くなったこと、表紙）"),
    ("strong", "言い切る・強調する（いちばん伝えたいこと、驚き）"),
    ("gentle", "やさしく・落ち着いて（補足、まとめ、断り）"),
    ("serious", "真剣に（注意、大事な条件）"),
    ("worried", "困った・心配そうに（困りごと、失敗、まだ出来ていないこと）"),
];

/// 気分ごとの抑揚（intonationScale）・高さ（pitchScale）・速さの倍率。
/// ふつう（normal）でも抑揚を VOICEVOX の既定（1.0）より強くし、単調に聞こえないようにする。
fn tone_params(mood: &str) -> (f64, f64, f64) {
    match mood {
        "bright" => (1.45, 0.03, 1.03),
        "strong" => (1.5, 0.01, 1.0),
        "gentle" => (1.2, -0.01, 0.97),
        "serious" => (1.1, -0.02, 0.96),
        "worried" => (1.15, -0.04, 0.94),
        _ => (1.3, 0.0, 1.0),
    }
}

/// 抑揚の決め方の版（音声の名前に入れる。決め方を変えたら上げて、作り直させる）。
pub const TONE_VERSION: &str = "tone1";

/// 気分の印が正しいか（空は normal と同じ）。
pub fn valid_mood(mood: &str) -> bool {
    mood.is_empty() || MOODS.iter().any(|(m, _)| *m == mood)
}

/// 声の人ごとの、気分に合うスタイル（VOICEVOX の話者の番号）。
/// （ふつう・明るく・強調・やさしく・真剣・困った）の順。その人のどのスタイルの番号からでも引ける。
const STYLES: &[(&[&str], [&str; 6])] = &[
    // 四国めたん：ノーマル 2・あまあま 0・ツンツン 6・セクシー 4・ささやき 36・ヒソヒソ 37
    (&["2", "0", "6", "4", "36", "37"], ["2", "0", "6", "4", "2", "2"]),
    // ずんだもん：ノーマル 3・あまあま 1・ツンツン 7・セクシー 5・ささやき 22・ヒソヒソ 38・ヘロヘロ 75・なみだめ 76
    (&["3", "1", "7", "5", "22", "38", "75", "76"], ["3", "1", "7", "5", "3", "76"]),
];

/// 気分に合わせて、話者の番号（スタイル）を選ぶ。スタイルを知らない声は、そのまま。
pub fn styled_speaker(speaker: &str, mood: &str) -> String {
    let i = match mood {
        "bright" => 1,
        "strong" => 2,
        "gentle" => 3,
        "serious" => 4,
        "worried" => 5,
        _ => 0,
    };
    STYLES.iter().find(|(ids, _)| ids.contains(&speaker)).map(|(_, st)| st[i].to_string()).unwrap_or_else(|| speaker.to_string())
}

/// 読み上げの設定に、気分の抑揚・高さ・速さを入れる（speed は台本の速さ。気分の倍率を掛ける）。
pub fn apply_tone(query: &str, mood: &str, speed: f64) -> String {
    let (into, pitch, mul) = tone_params(mood);
    let set = |q: &str, key: &str, v: f64| regex::Regex::new(&format!(r#""{key}"\s*:\s*[-+0-9.eE]+"#)).expect("正規表現").replace(q, format!("\"{key}\":{v}").as_str()).into_owned();
    let q = set(query, "speedScale", (speed * mul * 1000.0).round() / 1000.0);
    let q = set(&q, "intonationScale", into);
    set(&q, "pitchScale", pitch)
}

/// 気分付きで 1 つの文を読み上げ、WAV を返す（話者のスタイル選び・抑揚・標本化の周波数まで）。
pub fn speak(u: &Url, speaker: &str, mood: &str, speed: f64, text: &str) -> Result<Vec<u8>, String> {
    let sp = styled_speaker(speaker, mood);
    let q = audio_query(u, &sp, text).map_err(|e| format!("読みを作れません：{text}（{e}）"))?;
    synthesis(u, &sp, &set_sampling_rate(&apply_tone(&q, mood, speed), SAMPLING_RATE)).map_err(|e| format!("音声を作れません：{text}（{e}）"))
}

/// 読み上げの設定から、読み（カナ）を取り出す。
pub fn kana(query: &str) -> String {
    let re = regex::Regex::new(r#""kana"\s*:\s*"((?:[^"\\]|\\.)*)""#).expect("正規表現");
    let Some(c) = re.captures(query) else { return String::new() };
    unescape(&c[1])
}

fn unescape(s: &str) -> String {
    let mut o = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            o.push(c);
            continue;
        }
        match it.next() {
            Some('u') => {
                let h: String = it.by_ref().take(4).collect();
                if let Some(ch) = u32::from_str_radix(&h, 16).ok().and_then(char::from_u32) {
                    o.push(ch);
                }
            }
            Some('n') => o.push('\n'),
            Some('t') => o.push('\t'),
            Some(c) => o.push(c),
            None => {}
        }
    }
    o
}

/// 動いているコンテナの実行環境を、試す順に並べる（指定があれば、それだけ）。
pub fn pick_runtimes(given: &str) -> Vec<String> {
    if !given.is_empty() {
        return vec![given.to_string()];
    }
    RUNTIMES.iter().filter(|r| run_rt(r, &["info"], Duration::from_secs(30), &mut std::io::sink()).is_ok_and(|(ok, _)| ok)).map(|r| r.to_string()).collect()
}

/// VOICEVOX に届くようになった結果。
#[derive(Debug)]
pub struct Ready {
    /// VOICEVOX の版
    pub version: String,
    /// 届いた場所（URL を指定されていなければ、探して見つけた場所）
    pub url: Url,
    /// sdh コマンドがコンテナを起動したときは、その実行環境（docker など）。使い終わったら stop で止める
    pub started: Option<String>,
}

/// コンテナの中から、そのコンテナを動かしているホストを指す名前（podman・docker が用意する）。
const HOST_ALIASES: [&str; 2] = ["host.containers.internal", "host.docker.internal"];

/// sdh がコンテナ（開発コンテナなど）の中で動いているか。
fn in_container() -> bool {
    Path::new("/run/.containerenv").exists() || Path::new("/.dockerenv").exists()
}

/// VOICEVOX を探す場所。URL を指定されていなければ（auto）、この PC に加えて、コンテナの中からホストを指す名前も試す。
/// コンテナの中の 127.0.0.1 はコンテナ自身なので、ホストで動く VOICEVOX にはホストを指す名前でしか届かないため。
pub fn candidates(u: &Url, auto: bool) -> Vec<Url> {
    let mut out = vec![u.clone()];
    if auto && u.is_local() {
        for h in HOST_ALIASES {
            if (h, u.port).to_socket_addrs().is_ok_and(|mut a| a.next().is_some()) {
                out.push(Url { host: h.to_string(), port: u.port, base: u.base.clone() });
            }
        }
    }
    out
}

/// 探す場所を順に試し、最初に届いた場所と版を返す。
fn find(cands: &[Url]) -> Option<(Url, String)> {
    cands.iter().find_map(|c| version(c).map(|v| (c.clone(), v)))
}

/// コンテナの実行環境のコマンドを、時間を区切って動かす。返らなければ止めてエラーにする（黙って待ち続けない）。
/// 長くかかるときは、まだ待っていることを 30 秒ごとに log に書く。返すのは、成功したかと標準エラー出力。
fn run_rt(rt: &str, args: &[&str], limit: Duration, log: &mut dyn Write) -> Result<(bool, String), String> {
    let what = format!("{rt} {}", args.join(" "));
    let mut child = Command::new(rt)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{rt} を実行できません：{e}"))?;
    // 標準エラー出力は別のスレッドで読む（溜まって相手が止まらないように）
    let mut err = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut b = Vec::new();
        if let Some(e) = err.as_mut() {
            let _ = e.read_to_end(&mut b);
        }
        b
    });
    let t0 = Instant::now();
    let mut told = Duration::ZERO;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| format!("{what} を待てません：{e}"))? {
            let stderr = String::from_utf8_lossy(&reader.join().unwrap_or_default()).trim().to_string();
            return Ok((status.success(), stderr));
        }
        let el = t0.elapsed();
        if el >= limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{what} が {} 秒たっても終わらないので、止めました", limit.as_secs()));
        }
        if el >= told + Duration::from_secs(30) {
            told = el;
            let _ = writeln!(log, "{what} を待っています（{} 秒）", el.as_secs());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// VOICEVOX に届くようにする。届かなければ、この PC ならコンテナで起動して、応答を待つ。
/// auto（URL を指定されていない）なら、コンテナの中からホストで動く VOICEVOX も探す。
pub fn ensure(u: &Url, auto: bool, runtime: &str, wait: Duration, log: &mut dyn Write) -> Result<Ready, String> {
    let cands = candidates(u, auto);
    if let Some((url, version)) = find(&cands) {
        return Ok(Ready { version, url, started: None });
    }
    let tried = cands.iter().map(|c| c.to_string()).collect::<Vec<_>>().join("・");
    if !u.is_local() {
        return Err(format!("VOICEVOX に届きません（{u}）。この PC の外なので、起動できません。{u} の VOICEVOX を起動してください"));
    }
    let rts = pick_runtimes(runtime);
    let _ = writeln!(log, "VOICEVOX に届かないので（{tried}）、起動します");
    // 実行環境を順に試す。ある実行環境で起動できなければ、片付けてから次を試す
    let mut errs = vec![];
    if rts.is_empty() {
        errs.push("起動に使える podman・docker・nerdctl がありません（入っていないか、動いていない）".to_string());
    }
    let mut started = None;
    for rt in &rts {
        match start_with(rt, u, log) {
            Ok(()) => {
                started = Some(rt.clone());
                break;
            }
            Err(e) => {
                let _ = writeln!(log, "エラー：{e}");
                errs.push(e);
            }
        }
    }
    // コンテナで起動できなければ、VOICEVOX ENGINE をこの PC に入れて動かす。
    // 実行環境を指定されたとき（--runtime）は、その実行環境だけを使う（指定どおりに動かなかったことを、そのまま伝える）
    if started.is_none() && runtime.is_empty() {
        let _ = writeln!(log, "コンテナで起動できないので、VOICEVOX ENGINE をこの PC に入れて動かします");
        match local::install(log).and_then(|run| local::start(&run, u)) {
            Ok(()) => started = Some(LOCAL.to_string()),
            Err(e) => {
                let _ = writeln!(log, "エラー：{e}");
                errs.push(e);
            }
        }
    }
    let Some(rt) = started else {
        return Err(format!("VOICEVOX を起動できません（{}）", errs.join("／")));
    };
    let t0 = Instant::now();
    while t0.elapsed() < wait {
        if let Some((url, version)) = find(&cands) {
            let _ = writeln!(log, "起動しました");
            return Ok(Ready { version, url, started: Some(rt) });
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    // 応答しないものを残さない（残すと、sdh が起動したものとして止める手がかりが無くなる）
    if rt == LOCAL {
        local::stop();
    } else {
        let _ = run_rt(&rt, &["rm", "-f", CONTAINER], Duration::from_secs(60), &mut std::io::sink());
    }
    let what = if rt == LOCAL { "この PC に入れた VOICEVOX ENGINE".to_string() } else { format!("{rt} の {CONTAINER}") };
    Err(format!("VOICEVOX を起動しましたが、{} 秒待っても応答がありません（{tried}）。起動したもの（{what}）は止めました", wait.as_secs()))
}

/// 1 つの実行環境で、VOICEVOX のコンテナを起動する（応答は待たない）。
fn start_with(rt: &str, u: &Url, log: &mut dyn Write) -> Result<(), String> {
    let _ = writeln!(log, "{rt} で起動します");
    // 前に残ったもの（起動に失敗して作られただけのもの、ほかのポートの開き方で作ったもの）は使わずに消す。名前もぶつかるため
    let _ = run_rt(rt, &["rm", "-f", CONTAINER], Duration::from_secs(60), log);
    if !run_rt(rt, &["image", "inspect", IMAGE], Duration::from_secs(60), log).is_ok_and(|(ok, _)| ok) {
        let _ = writeln!(log, "イメージを取得します（初回だけ。数分かかります）");
        let (ok, err) = run_rt(rt, &["pull", IMAGE], Duration::from_secs(20 * 60), log)?;
        if !ok {
            return Err(format!("VOICEVOX のイメージを取得できません（{rt} pull {IMAGE} が失敗）：{err}"));
        }
    }
    // コンテナの中の sdh からは、ホストの 127.0.0.1 だけで開いたポートに届かない（ホストを指す名前で届くのは、全体で開いたとき）。
    // そのため、コンテナの中では全体で開く（この PC の外からも VOICEVOX に届く）。コンテナの外では 127.0.0.1 だけで開く
    let port = if in_container() { format!("{}:50021", u.port) } else { format!("127.0.0.1:{}:50021", u.port) };
    let r = run_rt(rt, &["run", "-d", "--rm", "--name", CONTAINER, "-p", &port, IMAGE], Duration::from_secs(120), log);
    let failed = match r {
        Ok((true, _)) => return Ok(()),
        Ok((false, err)) => format!("{rt} run が失敗。ポート {} がほかで使われていないか確かめてください：{err}", u.port),
        Err(e) => e,
    };
    // 作られただけで動かないコンテナを残さない
    let _ = run_rt(rt, &["rm", "-f", CONTAINER], Duration::from_secs(60), &mut std::io::sink());
    Err(failed)
}

/// sdh コマンドが起動したコンテナ（sdh-voicevox）を止める。人が自分で動かしていた VOICEVOX は止めない。止めたら true。
/// 実行環境を指定されていなければ、動いている実行環境のどれで起動したものでも止める。
/// runtime が LOCAL なら、この PC に入れて動かした VOICEVOX ENGINE を止める。指定が無ければ、それも止める。
pub fn stop(runtime: &str) -> bool {
    if runtime == LOCAL {
        return local::stop();
    }
    let mut any = runtime.is_empty() && local::stop();
    for rt in pick_runtimes(runtime) {
        any |= run_rt(&rt, &["stop", CONTAINER], Duration::from_secs(60), &mut std::io::sink()).is_ok_and(|(ok, _)| ok);
    }
    any
}

/// 1 件の音声を作り、dir（.sdh/explain）からの相対パスに置く。
/// 作りかけのファイルを残さないよう、別の名前に書いてから置き換える。
pub fn make_one(u: &Url, j: &VoiceJob, dir: &Path) -> Result<(), String> {
    if j.speaker.is_empty() {
        return Err(format!("話者の番号（voices の speaker）がありません：{}", j.audio));
    }
    let wav = speak(u, &j.speaker, &j.mood, j.speed, &j.say).map_err(|e| format!("{e}（{}）", j.audio))?;
    let path = dir.join(&j.audio);
    let tmp = path.with_extension(format!("part{}", std::process::id()));
    let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&tmp, &wav)).and_then(|_| std::fs::rename(&tmp, &path));
    written.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{} に書けません：{e}", path.display())
    })
}

/// 一覧の音声のうち、まだ無いものを作る。返すのは失敗の数。
pub fn make_missing(u: &Url, jobs: &[VoiceJob], dir: &Path, log: &mut dyn Write) -> usize {
    let mut fail = 0;
    for j in jobs {
        if std::fs::metadata(dir.join(&j.audio)).is_ok_and(|m| m.len() > 0) {
            continue;
        }
        match make_one(u, j, dir) {
            Ok(()) => {
                let _ = writeln!(log, "音声を作りました：{}", j.audio);
            }
            Err(e) => {
                let _ = writeln!(log, "{e}");
                fail += 1;
            }
        }
    }
    fail
}

/// 一覧の読み（カナ）を出す。返すのは失敗の数。
pub fn kana_list(u: &Url, jobs: &[VoiceJob], out: &mut dyn Write, log: &mut dyn Write) -> usize {
    let mut fail = 0;
    for j in jobs {
        match audio_query(u, &j.speaker, &j.say) {
            Ok(q) => {
                let _ = writeln!(out, "{}\n\t{}", j.say, kana(&q));
            }
            Err(e) => {
                let _ = writeln!(log, "読みを作れません：{}（{e}）", j.say);
                fail += 1;
            }
        }
    }
    fail
}

/// 読み（カナ）から、アクセントと区切りの印を除く。
fn plain_kana(k: &str) -> String {
    k.chars().filter(|c| !matches!(c, '\'' | '/' | '_' | '、' | ' ' | '　')).collect()
}

/// 字幕に、英字の語の読みをカタカナで書いたもの（例：.koya を「コヤ」、rm を「アールエム」）が無いかを調べる。
/// readings は（英字の語, その読み）、texts は（何番目のセリフか, 字幕）。字幕には英字の語のまま書き、読みは say に書く決まり。
pub fn kana_leaks(readings: &[(String, String)], texts: &[(usize, String)]) -> Vec<String> {
    let mut out = vec![];
    for (i, t) in texts {
        for (word, kana) in readings {
            let k = plain_kana(kana);
            if k.chars().count() >= 3 && t.contains(&k) && !t.contains(word.as_str()) {
                out.push(format!("steps の {} 番目：字幕に「{k}」とあります。本文の「{word}」の読みなら、字幕は「{word}」と書き、読みは say に書きます", i + 1));
            }
        }
    }
    out
}

/// 英字の語の読みを、VOICEVOX から取る（字幕の読み仮名を見つけるため）。
pub fn readings(u: &Url, speaker: &str, words: &[String]) -> Vec<(String, String)> {
    words.iter().filter_map(|w| audio_query(u, speaker, w).ok().map(|q| (w.clone(), kana(&q)))).collect()
}

#[cfg(test)]
mod tests;

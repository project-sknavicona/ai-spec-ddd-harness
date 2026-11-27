//! HTTP のサーバー。受けた要求を API の入口に渡し、返ってきた応答をそのまま返す。
//! 業務の判断は入口（`acceptance::Handler`）に 1 か所だけ置き、ここでは何も足さない。

use crate::acceptance::Handler;
use serde_json::json;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 入口：(メソッド, path, 本文) を受け、(状態コード, 本文) を返す。
pub type Entrance = Arc<dyn Fn(&str, &str, &str) -> (u16, String) + Send + Sync>;

const MAX_HEADER: usize = 16 * 1024;
const MAX_BODY: usize = 1024 * 1024;

/// 設定。待ち受ける場所は 127.0.0.1:8080 で、環境変数では変えない。
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub addr: String,
    pub db_path: PathBuf,
}

impl Config {
    pub const DEFAULT_ADDR: &'static str = "127.0.0.1:8080";
    pub const DEFAULT_DB: &'static str = "readinglog.db";

    /// 環境を引数に取る（テストが環境変数を書き換えなくて済む）。READINGLOG_DB が無いか空なら既定。
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Config {
        let db = get("READINGLOG_DB").filter(|s| !s.is_empty());
        Config {
            addr: Self::DEFAULT_ADDR.to_string(),
            db_path: PathBuf::from(db.unwrap_or_else(|| Self::DEFAULT_DB.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// 1 つの要求が届き終わるまでの期限。
    pub read_timeout: Duration,
}

/// DB を先に開き、次に待ち受ける（DB が開けないときに 8080 を塞がない）。
pub fn open(config: &Config) -> Result<(TcpListener, Entrance), String> {
    let handler = Handler::new(&config.db_path)
        .map_err(|e| format!("DB を開けません（{}）：{e}", config.db_path.display()))?;
    let listener = TcpListener::bind(&config.addr)
        .map_err(|e| format!("{} で待ち受けできません：{e}", config.addr))?;
    let entrance: Entrance = Arc::new(move |m: &str, p: &str, b: &str| handler.handle(m, p, b));
    Ok((listener, entrance))
}

/// 待ち受け続ける。接続ごとにスレッドを分け、1 つの接続が止まっても、ほかの接続を止めない。
pub fn serve(listener: TcpListener, entrance: Entrance, options: Options) {
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(s) => s,
            Err(_) => continue,
        };
        let entrance = entrance.clone();
        std::thread::spawn(move || handle_connection(stream, entrance, options));
    }
}

struct Request {
    method: String,
    path: String,
    body: String,
}

fn handle_connection(mut stream: TcpStream, entrance: Entrance, options: Options) {
    let (status, body) = match read_request(&mut stream, options.read_timeout) {
        Ok(req) => entrance(&req.method, &req.path, &req.body),
        Err(reason) => (400, json!({ "error": reason }).to_string()),
    };
    let _ = stream.set_write_timeout(Some(options.read_timeout));
    let _ = write_response(&mut stream, status, &body);
    // 未読のデータを残したまま閉じると、相手に RST が返り、応答が失われることがある。
    // 書き込み側だけ閉じ、残りを（上限と期限つきで）読み捨ててから閉じる。
    let _ = stream.shutdown(Shutdown::Write);
    drain(&mut stream);
    let _ = stream.shutdown(Shutdown::Both);
}

/// 読み捨てる。最大 4 MiB、最長 1 秒。
fn drain(stream: &mut TcpStream) {
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut left = 4 * 1024 * 1024usize;
    let mut chunk = [0u8; 8192];
    while left > 0 {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() || stream.set_read_timeout(Some(remaining)).is_err() {
            return;
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => left = left.saturating_sub(n),
        }
    }
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        422 => "Unprocessable Content",
        500 => "Internal Server Error",
        _ => "Unknown",
    }
}

/// 204 には本文も Content-Length も付けない。それ以外は Content-Length（バイト数）を付け、
/// 本文があるときは Content-Type を付ける。
fn write_response(stream: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let mut out = format!("HTTP/1.1 {} {}\r\n", status, reason_phrase(status));
    if status != 204 {
        if !body.is_empty() {
            out.push_str("Content-Type: application/json; charset=utf-8\r\n");
        }
        out.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    out.push_str("Connection: close\r\n\r\n");
    if status != 204 {
        out.push_str(body);
    }
    stream.write_all(out.as_bytes())?;
    stream.flush()
}

/// 期限（全体）までに 1 回分の読み取りをする。届かなければ Err。
fn read_some(stream: &mut TcpStream, buf: &mut Vec<u8>, deadline: Instant) -> Result<usize, String> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err("要求が期限までに届きませんでした".to_string());
    }
    stream.set_read_timeout(Some(remaining)).map_err(|e| e.to_string())?;
    let mut chunk = [0u8; 8192];
    match stream.read(&mut chunk) {
        Ok(n) => {
            buf.extend_from_slice(&chunk[..n]);
            Ok(n)
        }
        Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
            Err("要求が期限までに届きませんでした".to_string())
        }
        Err(e) => Err(format!("読み取りに失敗しました：{e}")),
    }
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn read_request(stream: &mut TcpStream, timeout: Duration) -> Result<Request, String> {
    let deadline = Instant::now() + timeout;
    let mut buf: Vec<u8> = Vec::new();
    let header_end = loop {
        if let Some(pos) = find_header_end(&buf) {
            if pos > MAX_HEADER {
                return Err("ヘッダーが大きすぎます".to_string());
            }
            break pos;
        }
        if buf.len() > MAX_HEADER {
            return Err("ヘッダーが大きすぎます".to_string());
        }
        if read_some(stream, &mut buf, deadline)? == 0 {
            return Err("ヘッダーが途中で切れています".to_string());
        }
    };
    let head = std::str::from_utf8(&buf[..header_end]).map_err(|_| "ヘッダーが UTF-8 ではありません".to_string())?;
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let parts: Vec<&str> = request_line.split(' ').collect();
    if parts.len() != 3 || parts[0].is_empty() || parts[1].is_empty() || !matches!(parts[2], "HTTP/1.1" | "HTTP/1.0") {
        return Err("要求行が読めません".to_string());
    }
    let mut content_length: Option<usize> = None;
    for line in lines {
        let (name, value) = line.split_once(':').ok_or("ヘッダーの行が正しくありません")?;
        if name.is_empty() || name.contains(' ') {
            return Err("ヘッダーの行が正しくありません".to_string());
        }
        if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err("Transfer-Encoding には対応していません".to_string());
        }
        if name.eq_ignore_ascii_case("content-length") {
            if content_length.is_some() {
                return Err("Content-Length が重複しています".to_string());
            }
            let v = value.trim();
            if v.is_empty() || !v.bytes().all(|c| c.is_ascii_digit()) {
                return Err("Content-Length は数字だけです".to_string());
            }
            // 桁あふれは「大きすぎる」として扱う
            let n: usize = v.parse().unwrap_or(usize::MAX);
            if n > MAX_BODY {
                return Err("本文が大きすぎます".to_string());
            }
            content_length = Some(n);
        }
    }
    let want = content_length.unwrap_or(0);
    let mut body: Vec<u8> = buf[header_end + 4..].to_vec();
    while body.len() < want {
        if read_some(stream, &mut body, deadline)? == 0 {
            return Err("本文が途中で切れています".to_string());
        }
    }
    body.truncate(want);
    let body = String::from_utf8(body).map_err(|_| "本文が UTF-8 ではありません".to_string())?;
    Ok(Request { method: parts[0].to_string(), path: parts[1].to_string(), body })
}

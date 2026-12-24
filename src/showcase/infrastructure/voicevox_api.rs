//! VOICEVOX ENGINE の Web API（HTTP/1.1。1 回ごとに接続を切る）。

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::showcase::domain::voice_engine::EngineUrl;

const CONNECT_LIMIT: Duration = Duration::from_secs(5);

/// VOICEVOX のバージョン。接続できなければ None。
pub fn version(url: &EngineUrl) -> Option<String> {
    let response = request(url, "GET", "/version", b"", Duration::from_secs(5)).ok()?;
    (response.status == 200).then(|| String::from_utf8_lossy(&response.body).trim().trim_matches('"').to_string())
}

/// 文から、読みと読み上げの設定（JSON）を作る。
pub fn audio_query(url: &EngineUrl, speaker: &str, text: &str) -> Result<String, String> {
    let path = format!("/audio_query?speaker={}&text={}", percent_encode(speaker), percent_encode(text));
    let body = post(url, "audio_query", &path, b"", Duration::from_secs(30))?;
    String::from_utf8(body).map_err(|_| "audio_query の応答が UTF-8 ではありません".to_string())
}

/// 設定から音声（WAV）を作る。
pub fn synthesis(url: &EngineUrl, speaker: &str, query: &str) -> Result<Vec<u8>, String> {
    let path = format!("/synthesis?speaker={}", percent_encode(speaker));
    post(url, "synthesis", &path, query.as_bytes(), Duration::from_secs(120))
}

/// 名前を引けるか。
pub fn has_address(host: &str, port: u16) -> bool {
    (host, port).to_socket_addrs().is_ok_and(|mut found| found.next().is_some())
}

fn post(url: &EngineUrl, name: &str, path: &str, body: &[u8], limit: Duration) -> Result<Vec<u8>, String> {
    let response = request(url, "POST", path, body, limit)?;
    if response.status != 200 {
        return Err(format!("{name} が {} を返しました：{}", response.status, String::from_utf8_lossy(&response.body)));
    }
    Ok(response.body)
}

#[derive(Debug, PartialEq)]
struct Response {
    status: u16,
    body: Vec<u8>,
}

/// limit は、読み書き 1 回ごとの時間の上限。
fn request(url: &EngineUrl, method: &str, path: &str, body: &[u8], limit: Duration) -> Result<Response, String> {
    let mut stream = connect(url)?;
    let _ = stream.set_read_timeout(Some(limit));
    let _ = stream.set_write_timeout(Some(limit));
    let head = format!(
        "{method} {}{path} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        url.base,
        url.bracketed_host(),
        url.port,
        body.len()
    );
    stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body)).map_err(|e| format!("{url} に送れません：{e}"))?;
    let mut raw = vec![];
    stream.read_to_end(&mut raw).map_err(|e| format!("{url} から受け取れません：{e}"))?;
    parse_response(&raw)
}

fn connect(url: &EngineUrl) -> Result<TcpStream, String> {
    let addresses = (url.host.as_str(), url.port).to_socket_addrs().map_err(|e| format!("{url} のホスト名を解決できません：{e}"))?;
    let mut reason = "宛先がありません".to_string();
    for address in addresses {
        match TcpStream::connect_timeout(&address, CONNECT_LIMIT) {
            Ok(stream) => return Ok(stream),
            Err(e) => reason = e.to_string(),
        }
    }
    Err(format!("{url} に接続できません：{reason}"))
}

/// 応答を読む。宣言された長さより短ければ、途中で切れているので誤りにする。
fn parse_response(raw: &[u8]) -> Result<Response, String> {
    let (head, body) = split_at_mark(raw, b"\r\n\r\n").ok_or("応答の形が違います（見出しの終わりがない）")?;
    let head = String::from_utf8_lossy(head);
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or_default();
    let status = status_line.split_whitespace().nth(1).and_then(|code| code.parse().ok());
    let status = status.ok_or("応答の形が違います（状態の行が読めない）")?;
    let headers: Vec<(String, &str)> =
        lines.filter_map(|line| line.split_once(':')).map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim())).collect();
    let is_chunked = headers.iter().any(|(name, value)| name == "transfer-encoding" && value.to_ascii_lowercase().contains("chunked"));
    let length = headers.iter().rfind(|(name, _)| name == "content-length").and_then(|(_, value)| value.parse::<usize>().ok());
    let body = match length {
        _ if is_chunked => join_chunks(body)?,
        Some(length) => body.get(..length).ok_or("応答が途中で切れています")?.to_vec(),
        None => body.to_vec(),
    };
    Ok(Response { status, body })
}

/// 分割して送られた本文をつなぐ。
fn join_chunks(mut rest: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    loop {
        let (size, after) = split_at_mark(rest, b"\r\n").ok_or("chunked の形が違います")?;
        let size = String::from_utf8_lossy(size);
        let size = size.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(size, 16).map_err(|_| "chunked の大きさが読めません")?;
        if size == 0 {
            return Ok(out);
        }
        out.extend_from_slice(after.get(..size).ok_or("chunked が途中で切れています")?);
        rest = after.get(size + 2..).ok_or("chunked が途中で切れています")?;
    }
}

fn split_at_mark<'a>(bytes: &'a [u8], mark: &[u8]) -> Option<(&'a [u8], &'a [u8])> {
    let at = bytes.windows(mark.len()).position(|w| w == mark)?;
    Some((&bytes[..at], &bytes[at + mark.len()..]))
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b.into()),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responses() {
        let body = |raw: &str| parse_response(raw.as_bytes()).map(|r| String::from_utf8(r.body).unwrap());
        assert_eq!(body("HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabcdef"), Ok("abc".into()));
        assert_eq!(body("HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3;x=1\r\nabc\r\n2\r\nde\r\n0\r\n\r\n"), Ok("abcde".into()));
        assert_eq!(body("HTTP/1.0 200 OK\r\n\r\nabc"), Ok("abc".into()));
        assert_eq!(body("HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc"), Err("応答が途中で切れています".into()));
        assert_eq!(body("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n9\r\nabc"), Err("chunked が途中で切れています".into()));
        assert!(body("garbage").is_err() && body("HTTP/1.1\r\n\r\n").is_err());
        assert_eq!(parse_response(b"HTTP/1.1 422 x\r\n\r\n").unwrap().status, 422);
    }

    #[test]
    fn encodes_bytes() {
        assert_eq!(percent_encode("a b/あ~"), "a%20b%2F%E3%81%82~");
    }
}

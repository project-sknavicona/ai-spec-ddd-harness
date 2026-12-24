//! 資料のサーバーが使う HTTP/1.1。1 回の接続で 1 つの要求に答え、接続を切る。

use std::io::{self, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::showcase::domain::web::{Request, Response};

/// 使用中のときに、続けて試すポートの数。
const PORT_TRIES: u16 = 10;
/// 要求の見出しの長さの上限。
const LONGEST_HEAD: usize = 16 * 1024;
const READ_LIMIT: Duration = Duration::from_secs(10);

/// 待ち受けているポート。
pub struct Listener(TcpListener);

impl Listener {
    /// 待ち受けを始める。使用中なら、次のポートを試す。LAN 内のほかの PC からも見られるように、すべてのアドレスで待ち受ける。
    pub fn listen(port: u16) -> io::Result<Listener> {
        let mut last = io::Error::other("待ち受けられません");
        for port in port..port.saturating_add(PORT_TRIES) {
            match TcpListener::bind(("0.0.0.0", port)) {
                Ok(listener) => return Ok(Listener(listener)),
                Err(reason) => last = reason,
            }
        }
        Err(last)
    }

    pub fn port(&self) -> io::Result<u16> {
        Ok(self.0.local_addr()?.port())
    }

    /// 届いた接続を、届いた順に返し続ける。
    pub fn connections(&self) -> impl Iterator<Item = Connection> + '_ {
        self.0.incoming().flatten().map(Connection)
    }
}

/// 1 つの要求が届く接続。
pub struct Connection(TcpStream);

impl Connection {
    /// 要求を読み、answer の応答を返して、接続を切る。
    pub fn answer(mut self, answer: &dyn Fn(&Request) -> Response) -> io::Result<()> {
        let request = read_request(&mut self.0)?;
        write_response(&mut self.0, &answer(&request))
    }
}

/// 要求を読む。本文は読まない。
fn read_request(stream: &mut TcpStream) -> io::Result<Request> {
    stream.set_read_timeout(Some(READ_LIMIT))?;
    let mut head = vec![];
    let mut chunk = [0u8; 2048];
    while !head.windows(4).any(|end| end == b"\r\n\r\n") && head.len() < LONGEST_HEAD {
        let length = stream.read(&mut chunk)?;
        if length == 0 {
            break;
        }
        head.extend_from_slice(&chunk[..length]);
    }
    let head = String::from_utf8_lossy(&head);
    let mut words = head.lines().next().unwrap_or_default().split_whitespace().map(str::to_string);
    Ok(Request { method: words.next().unwrap_or_default(), target: words.next().unwrap_or_default() })
}

fn write_response(stream: &mut TcpStream, response: &Response) -> io::Result<()> {
    let Response { status, content_type, body } = response;
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        503 => "Service Unavailable",
        _ => "Error",
    };
    let length = body.len();
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {length}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

/// LAN 内のほかの PC から見た、この PC のアドレス。分からなければ None。
pub fn lan_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    // UDP の connect は、使うアドレスを決めるだけで、何も送らない。宛先は、文書の例に使うアドレス
    socket.connect("192.0.2.1:9").ok()?;
    let address = socket.local_addr().ok()?.ip();
    (!address.is_loopback() && !address.is_unspecified()).then_some(address)
}

/// ブラウザーで開く。開くコマンドが無ければ、何もしない。
pub fn open_browser(url: &str) {
    let commands: &[(&str, &[&str])] = if cfg!(windows) {
        &[("cmd", &["/C", "start", ""])]
    } else if cfg!(target_os = "macos") {
        &[("open", &[])]
    } else {
        &[("xdg-open", &[]), ("wslview", &[])]
    };
    let start = |(program, args): &(&str, &[&str])| {
        Command::new(program).args(*args).arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
    };
    let _ = commands.iter().any(start);
}

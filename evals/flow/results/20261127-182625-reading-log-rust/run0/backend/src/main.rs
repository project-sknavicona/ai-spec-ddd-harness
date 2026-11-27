//! HTTP のサーバー。受けた要求を Handler に渡して、応答を返すだけ。
use readinglog::acceptance::Handler;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        409 => "Conflict",
        _ => "Internal Server Error",
    }
}

fn serve(mut stream: TcpStream, handler: &Handler) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0u8; content_length.min(1 << 20)];
    reader.read_exact(&mut body)?;
    let body = String::from_utf8_lossy(&body).to_string();
    let (status, out) = handler.handle(&method, &path, &body);
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        reason(status),
        out.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(out.as_bytes())
}

fn main() {
    let db = std::env::var("READINGLOG_DB").unwrap_or_else(|_| "readinglog.db".into());
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let handler = Arc::new(Handler::new(Path::new(&db)).expect("データベースを開けません"));
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).expect("ポートを開けません");
    eprintln!("http://127.0.0.1:{port} で待ち受けています（データベース：{db}）");
    for stream in listener.incoming().flatten() {
        let handler = Arc::clone(&handler);
        std::thread::spawn(move || {
            let _ = serve(stream, &handler);
        });
    }
}

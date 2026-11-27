//! HTTP のサーバー：受けた要求を Handler に渡して、応答を返すだけ。
use std::path::PathBuf;

use readinglog::acceptance::Handler;
use tiny_http::{Header, Method, Response, Server};

fn main() {
    let db = std::env::var("READINGLOG_DB").unwrap_or_else(|_| "readinglog.db".to_string());
    let handler = match Handler::new(&PathBuf::from(&db)) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("データベースを開けません（{db}）：{e}");
            std::process::exit(1);
        }
    };
    let server = Server::http("127.0.0.1:8080").unwrap_or_else(|e| {
        eprintln!("127.0.0.1:8080 で待ち受けられません：{e}");
        std::process::exit(1);
    });
    for mut request in server.incoming_requests() {
        let method = match request.method() {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Delete => "DELETE",
            _ => "OTHER",
        };
        let url = request.url().to_string();
        let mut body = String::new();
        let _ = std::io::Read::read_to_string(request.as_reader(), &mut body);
        let (status, text) = handler.handle(method, &url, &body);
        let mut response = Response::from_string(text).with_status_code(status);
        response.add_header(Header::from_bytes("Content-Type", "application/json; charset=utf-8").unwrap());
        let _ = request.respond(response);
    }
}

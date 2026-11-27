//! HTTP のサーバー。受けた要求を Handler に渡して、応答を返す。

use readinglog::acceptance::Handler;
use std::io::Read;
use std::path::PathBuf;

fn main() {
    let db = std::env::var("READINGLOG_DB").unwrap_or_else(|_| "readinglog.sqlite".to_string());
    let handler = Handler::new(&PathBuf::from(db)).expect("データベースを開けません");
    let server = tiny_http::Server::http("127.0.0.1:8080").expect("127.0.0.1:8080 を待ち受けられません");
    for mut request in server.incoming_requests() {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let method = request.method().as_str().to_string();
        let url = request.url().to_string();
        let (status, text) = handler.handle(&method, &url, &body);
        let mut response = tiny_http::Response::from_string(text).with_status_code(status);
        response.add_header(
            tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..]).unwrap(),
        );
        let _ = request.respond(response);
    }
}

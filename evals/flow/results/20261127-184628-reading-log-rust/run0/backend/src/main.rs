//! HTTP のサーバー。受けた要求を `Handler` に渡して、応答を返す。
use readinglog::acceptance::Handler;
use std::io::Read;
use std::path::PathBuf;

fn main() {
    let db = std::env::var("READINGLOG_DB").unwrap_or_else(|_| "readinglog.db".to_string());
    let handler = match Handler::new(&PathBuf::from(&db)) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("データベースを開けません（{db}）：{e}");
            std::process::exit(1);
        }
    };
    let addr = "127.0.0.1:8080";
    let server = match tiny_http::Server::http(addr) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{addr} で待ち受けられません：{e}");
            std::process::exit(1);
        }
    };
    eprintln!("{addr} で待ち受けています（データベース：{db}）");
    for mut request in server.incoming_requests() {
        let method = request.method().as_str().to_string();
        let url = request.url().to_string();
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            let _ = request.respond(tiny_http::Response::from_string("").with_status_code(400));
            continue;
        }
        let (status, text) = handler.handle(&method, &url, &body);
        let mut response = tiny_http::Response::from_string(text).with_status_code(status);
        if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", "application/json; charset=utf-8") {
            response = response.with_header(h);
        }
        let _ = request.respond(response);
    }
}

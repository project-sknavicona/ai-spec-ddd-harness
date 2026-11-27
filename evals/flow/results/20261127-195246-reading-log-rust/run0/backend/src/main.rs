//! HTTP サーバー：受けた要求を `Handler` に渡して、応答を返す。
//! 待ち受けは 127.0.0.1:8080。データベースのファイルは、環境変数 READINGLOG_DB（既定は readinglog.db）。

use readinglog::acceptance::Handler;
use std::io::Read;
use std::path::PathBuf;
use tiny_http::{Header, Response, Server, StatusCode};

fn main() {
    let db_path = PathBuf::from(std::env::var("READINGLOG_DB").unwrap_or_else(|_| "readinglog.db".to_string()));
    let handler = match Handler::new(&db_path) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("データベースを開けませんでした（{}）：{e}", db_path.display());
            std::process::exit(1);
        }
    };
    let server = match Server::http("127.0.0.1:8080") {
        Ok(s) => s,
        Err(e) => {
            eprintln!("127.0.0.1:8080 で待ち受けられませんでした：{e}");
            std::process::exit(1);
        }
    };
    eprintln!("127.0.0.1:8080 で待ち受けています（データベース：{}）", db_path.display());
    for mut request in server.incoming_requests() {
        let mut body = String::new();
        if request.as_reader().read_to_string(&mut body).is_err() {
            body.clear();
        }
        let method = request.method().as_str().to_string();
        let url = request.url().to_string();
        let (status, text) = handler.handle(&method, &url, &body);
        let mut response = Response::from_string(text).with_status_code(StatusCode(status));
        if let Ok(header) = Header::from_bytes("Content-Type", "application/json; charset=utf-8") {
            response = response.with_header(header);
        }
        if let Err(e) = request.respond(response) {
            eprintln!("応答を返せませんでした：{e}");
        }
    }
}

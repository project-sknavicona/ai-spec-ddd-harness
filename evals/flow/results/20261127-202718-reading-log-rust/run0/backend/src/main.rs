use readinglog::{acceptance::Handler, server};
use std::path::PathBuf;

fn main() {
    let db = std::env::var("READINGLOG_DB").unwrap_or_else(|_| "readinglog.sqlite3".to_string());
    let handler = Handler::new(&PathBuf::from(db)).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    println!("127.0.0.1:8080 で待ち受けます");
    if let Err(e) = server::serve("127.0.0.1:8080", handler) {
        eprintln!("サーバーを起動できません: {e}");
        std::process::exit(1);
    }
}

//! 読書履歴のバックエンドの実行ファイル。127.0.0.1:8080 で待ち受ける。

use readinglog::server::{open, serve, Config, Options};
use std::time::Duration;

fn main() {
    let config = Config::from_env(|k| std::env::var(k).ok());
    match open(&config) {
        Ok((listener, entrance)) => {
            eprintln!("待ち受け：{}（DB：{}）", config.addr, config.db_path.display());
            serve(listener, entrance, Options { read_timeout: Duration::from_secs(5) });
        }
        Err(reason) => {
            eprintln!("{reason}");
            std::process::exit(1);
        }
    }
}

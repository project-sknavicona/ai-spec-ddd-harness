//! 資料のサーバーを動かす。資料を作る処理は、呼び出し元が渡す。

use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::Receiver;

use super::figure_audio::FigureAudio;
use crate::showcase::domain::web::{Request, Response};
use crate::showcase::infrastructure::http_server::{self, Listener};
use crate::showcase::infrastructure::zip_file;

/// 待ち受けているサーバー。
pub struct WebServer {
    listener: Listener,
    pub port: u16,
}

impl WebServer {
    /// 待ち受けを始める。使用中なら、次の番号を順に 10 個まで試す。
    pub fn listen(port: u16) -> io::Result<WebServer> {
        let listener = Listener::listen(port)?;
        let port = listener.port().unwrap_or(port);
        Ok(WebServer { listener, port })
    }

    /// 要求に答え続ける。戻らない。端末に出す行は lines から受け取り、このスレッドだけが log に書く。
    pub fn run(&self, audio: &FigureAudio, lines: &Receiver<String>, log: &mut dyn Write, answer: &(dyn Fn(&Request) -> Response + Sync)) {
        std::thread::scope(|threads| {
            threads.spawn(|| audio.keep_stopping_idle());
            threads.spawn(|| {
                for connection in self.listener.connections() {
                    threads.spawn(move || {
                        // 途中で切れた接続には、答える相手がいない
                        let _ = connection.answer(answer);
                    });
                }
            });
            for line in lines {
                let _ = writeln!(log, "{line}");
                let _ = log.flush();
            }
        });
    }
}

/// LAN 内のほかの PC から見た、この PC のアドレス。分からなければ None。
pub fn lan_address() -> Option<String> {
    http_server::lan_address().map(|address| address.to_string())
}

/// ブラウザーで開く。開けなくても、続ける。
pub fn open_browser(url: &str) {
    http_server::open_browser(url);
}

/// 資料を zip に書く。
pub fn write_zip(path: &Path, files: &[(String, Vec<u8>)]) -> io::Result<()> {
    zip_file::write(path, files)
}

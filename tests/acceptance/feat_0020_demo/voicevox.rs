//! VOICEVOX をまねる HTTP サーバー。空いているポートで動き、受け取った要求を残す。

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// audio_query の応答のうち、文によらない部分。
pub const QUERY: &str = r#""accent_phrases":[{"moras":[{"text":"ア","pitch":5.25}]}],"speedScale":1.0,"pitchScale":0.1,"outputSamplingRate":24000"#;

/// 文を渡されたときの返し方。
#[derive(Clone, Default)]
pub struct Behavior {
    /// この文の audio_query に 422 を返す
    pub refused: String,
    /// この文の synthesis の本文を、途中までしか返さない
    pub cut: String,
    /// このファイルがある間だけ応答する。None ならいつも応答する
    pub while_exists: Option<PathBuf>,
}

/// 受け取った要求。
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Version,
    Query { text: String },
    Synthesis { body: String },
}

pub struct FakeVoicevox {
    pub port: u16,
    requests: Arc<Mutex<Vec<Request>>>,
    stopping: Arc<AtomicBool>,
    server: Option<JoinHandle<()>>,
}

impl FakeVoicevox {
    pub fn start(behavior: Behavior) -> FakeVoicevox {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (requests, stopping) = (Arc::new(Mutex::new(vec![])), Arc::new(AtomicBool::new(false)));
        let (log, stop) = (requests.clone(), stopping.clone());
        let server = std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                // 応答しない間は、接続をすぐに閉じる
                if behavior.while_exists.as_ref().is_none_or(|mark| mark.exists()) {
                    let _ = answer(stream.unwrap(), &behavior, &log);
                }
            }
        });
        FakeVoicevox { port, requests, stopping, server: Some(server) }
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// 受け取った要求を取り出す。次からは、その後の要求だけになる。
    pub fn take(&self) -> Vec<Request> {
        std::mem::take(&mut self.requests.lock().unwrap())
    }

    /// 読み上げを頼まれた文。
    pub fn texts(&self) -> Vec<String> {
        let texts = self.take().into_iter().filter_map(|r| if let Request::Query { text } = r { Some(text) } else { None }).collect();
        println!("実際: VOICEVOX が受け取った text={texts:?}");
        texts
    }
}

impl Drop for FakeVoicevox {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::SeqCst);
        // 接続を待っているスレッドを、終わらせるために起こす
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        let _ = self.server.take().unwrap().join();
    }
}

fn answer(mut stream: TcpStream, behavior: &Behavior, log: &Mutex<Vec<Request>>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':').filter(|(name, _)| name.eq_ignore_ascii_case("content-length")) {
            length = value.trim().parse().unwrap_or_else(|_| panic!("{name}: {value}"));
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let body = String::from_utf8(body).unwrap();
    let path = first.split(' ').nth(1).unwrap_or_default();
    let (request, status, content, declared) = if path.starts_with("/version") {
        (Request::Version, 200, b"\"0.26.1\"".to_vec(), None)
    } else if let Some((_, text)) = path.split_once("text=") {
        let text = percent_decode(text);
        let status = if !behavior.refused.is_empty() && text == behavior.refused { 422 } else { 200 };
        // 後の synthesis で文が分かるように、応答に文を入れる
        let query = format!("{{{QUERY},\"kana\":\"{text}\"}}");
        (Request::Query { text }, status, query.into_bytes(), None)
    } else {
        let sound = wav();
        let is_cut = !behavior.cut.is_empty() && body.contains(&format!("\"{}\"", behavior.cut));
        let declared = is_cut.then_some(sound.len());
        let sound = if is_cut { sound[..sound.len() / 2].to_vec() } else { sound };
        (Request::Synthesis { body }, 200, sound, declared)
    };
    log.lock().unwrap().push(request);
    let length = declared.unwrap_or(content.len());
    write!(stream, "HTTP/1.1 {status} x\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n")?;
    stream.write_all(&content)
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut at) = (vec![], 0);
    while at < bytes.len() {
        if bytes[at] == b'%' {
            out.push(u8::from_str_radix(&text[at + 1..at + 3], 16).unwrap());
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

/// 0.25 秒の無音。
fn wav() -> Vec<u8> {
    let samples = vec![0u8; 8000];
    let mut out = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
    out.extend(16000u32.to_le_bytes());
    out.extend(32000u32.to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend((samples.len() as u32).to_le_bytes());
    out.extend(samples);
    out
}

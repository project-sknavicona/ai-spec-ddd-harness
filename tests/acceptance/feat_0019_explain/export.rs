//! sdh explain --export：サーバー無しで読める zip。

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;

use sdh::foundation::infrastructure::{clock, files};

use super::running::*;
use super::voicevox::{Behavior, FakeVoicevox};
use crate::support::confirming::Confirming;
use crate::support::{Workspace, run_sdh};

pub const ZIP: &str = ".sdh/explain/export/sdh-explain.zip";
const NO_VOICE: [&str; 2] = ["--export", "--no-voice"];

/// zip の 1 ファイル。
struct Entry {
    name: String,
    /// 名前が UTF-8 であることを表すフラグ
    is_utf8: bool,
    /// 圧縮の方法。0 は無圧縮
    method: u16,
    content: Vec<u8>,
}

/// zip の一覧（最後にある）と中身を読む。
fn entries(zip: &[u8]) -> Vec<Entry> {
    let two = |at: usize| u16::from_le_bytes([zip[at], zip[at + 1]]);
    let four = |at: usize| u32::from_le_bytes(zip[at..at + 4].try_into().unwrap()) as usize;
    let end = zip.len() - 22;
    assert_eq!(&zip[end..end + 4], b"PK\x05\x06");
    let mut at = four(end + 16);
    let mut entries = vec![];
    for _ in 0..two(end + 10) {
        assert_eq!(&zip[at..at + 4], b"PK\x01\x02");
        let length = usize::from(two(at + 28));
        let start = four(at + 42);
        let content = start + 30 + usize::from(two(start + 26)) + usize::from(two(start + 28));
        entries.push(Entry {
            name: String::from_utf8(zip[at + 46..at + 46 + length].to_vec()).unwrap(),
            is_utf8: two(at + 8) & 0x0800 != 0,
            method: two(at + 10),
            content: zip[content..content + four(at + 24)].to_vec(),
        });
        at += 46 + length + usize::from(two(at + 30)) + usize::from(two(at + 32));
    }
    entries
}

/// 書き出した zip の、名前と中身。
pub fn exported(w: &Workspace, path: &str) -> BTreeMap<String, Vec<u8>> {
    let entries = entries(&std::fs::read(w.join(path)).unwrap());
    let files: BTreeMap<String, Vec<u8>> = entries.into_iter().map(|entry| (entry.name, entry.content)).collect();
    println!("実際: zip の中のファイル={:#?}", files.keys().collect::<Vec<_>>());
    files
}

fn audio_names(files: &BTreeMap<String, Vec<u8>>) -> Vec<&str> {
    files.keys().filter_map(|name| name.strip_prefix("資料/audio/")).collect()
}

/// デモもある、すべての資料がそろう案件。
fn with_demo() -> Confirming {
    let c = whole();
    c.0.write("demo/product.html", "<p>デモ</p>").write("demo/product.yaml", "format: sdh/demo@1\nkind: product\ntitle: 朝の一覧\nscenes: [{ title: 一覧, narration: 開きます。 }]\n");
    c
}

#[test]
fn ac_0019_35_files_in_zip() {
    let c = with_demo();
    let out = explain(&c.0, &NO_VOICE);
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("出力しました"));
    let files = exported(&c.0, ZIP);
    let top: Vec<&String> = files.keys().filter(|name| !name.starts_with("資料/")).collect();
    assert_eq!(top, ["はじめに開く.html"]);
    let wanted = [
        "index.html", "spec.html", "stories/index.html", "stories/STORY-0001.html", "demo.html", "demo/product.html", "decisions.html", "map.html", "visual.html",
        "design/feature.html", "fulltext/feature--FEAT-0001.html", "source/feature.html", "checks/feature.html", "changes/change-CHG-0001.html", "adr/ADR-0001.html",
        "search.js", "はじめに.txt",
    ];
    for name in wanted {
        assert!(files.contains_key(&format!("資料/{name}")), "{name}");
    }
    assert!(!files.contains_key("資料/demo/product.yaml"));
}

#[test]
fn ac_0019_36_links_stay_in_zip() {
    let c = with_demo();
    explain(&c.0, &NO_VOICE);
    let files = exported(&c.0, ZIP);
    let (link, script) = (regex::Regex::new(r#"\s(?:href|src)="([^"]*)""#).unwrap(), regex::Regex::new(r"(?s)<script.*?</script>").unwrap());
    let mut checked = 0;
    for (name, content) in files.iter().filter(|(name, _)| name.ends_with(".html") && !name.starts_with("資料/demo/")) {
        let html = String::from_utf8(content.clone()).unwrap();
        for found in link.captures_iter(&script.replace_all(&html, "")) {
            let url = &found[1];
            assert!(!url.starts_with('/') && !url.starts_with("http://127.0.0.1"), "{name}: {url}");
            let path = url.split(['#', '?']).next().unwrap();
            if path.is_empty() || path.contains(':') {
                continue;
            }
            let folder = name.rsplit_once('/').map_or("", |(folder, _)| folder);
            let target = sdh::foundation::domain::path::clean(&format!("{folder}/{path}"));
            assert!(files.contains_key(target.trim_start_matches('/')), "{name}: {url}");
            checked += 1;
        }
    }
    println!("実際: 行き先を調べたリンク={checked}");
    assert!(checked > 100);
}

#[test]
fn ac_0019_37_date_of_export() {
    let c = whole();
    // 日付をまたいだときは、前後どちらかの日になる
    let days = || {
        let now = clock::now_rfc3339();
        let [year, month, day] = [0..4, 5..7, 8..10].map(|part| now[part].parse::<u32>().unwrap());
        format!("{year} 年 {month} 月 {day} 日 時点の資料です。")
    };
    let before = days();
    explain(&c.0, &NO_VOICE);
    let notes = [before, days()];
    println!("実際: 今日の文={notes:?}");
    let files = exported(&c.0, ZIP);
    for name in ["資料/index.html", "資料/spec.html"] {
        let html = String::from_utf8(files[name].clone()).unwrap();
        assert!(notes.iter().any(|note| html.contains(note)), "{name}");
    }
}

#[test]
fn ac_0019_38_output_path() {
    let (c, other) = (whole(), Workspace::empty());
    let path = other.join("x/a.zip");
    assert_eq!(explain(&c.0, &["--export", "--no-voice", "--out", path.to_str().unwrap()]).code, 0);
    assert!(exported(&other, "x/a.zip").len() > 10);
    // ファイルの下には、フォルダーも zip も作れない
    other.write("file", "x");
    let path = other.join("file/a.zip");
    assert_eq!(explain(&c.0, &["--export", "--no-voice", "--out", path.to_str().unwrap()]).code, 1);
    println!("実際: ファイル={:?}", other.files());
    assert_eq!(other.files(), ["file", "x/a.zip"]);
}

#[test]
fn ac_0019_39_other_tools_can_read_zip() {
    let c = with_demo();
    explain(&c.0, &NO_VOICE);
    let zip = c.0.join(ZIP);
    let read = entries(&std::fs::read(&zip).unwrap());
    assert!(read.iter().all(|entry| entry.is_utf8 && entry.method == 0));
    let to = Workspace::empty();
    // unzip は、CRC-32 が合わなければ失敗する
    let out = Command::new("unzip").arg("-q").arg(&zip).arg("-d").arg(to.path()).env("LC_ALL", "C.UTF-8").output().expect("unzip が要ります");
    println!("実際: unzip の結果={}・{}", out.status, String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success());
    let found = files::walk(to.path(), &|_| false);
    println!("実際: 展開したファイル={} 件", found.len());
    assert_eq!(found.len(), read.len());
    for entry in read {
        assert!(std::fs::read(to.join(&entry.name)).unwrap() == entry.content, "{}", entry.name);
    }
}

#[test]
fn ac_0019_40_audio_is_mp3() {
    let c = whole();
    // 1 秒の無音
    let out = explain(&c.0, &["--export", "--url", &voicevox_returning(wav(1, 16, 32000))]);
    assert_eq!(out.code, 0);
    let files = exported(&c.0, ZIP);
    let names = audio_names(&files);
    assert!(!names.is_empty());
    for name in names {
        let stem = name.strip_suffix(".mp3").unwrap_or_else(|| panic!("{name}"));
        let wav = std::fs::read(c.0.join(&format!(".sdh/explain/audio/{stem}.wav"))).unwrap().len();
        let mp3 = files[&format!("資料/audio/{name}")].len();
        println!("実際: {name}：{wav} → {mp3} バイト");
        assert!(mp3 * 4 < wav);
    }
}

/// 図の読み上げの音声の数。
fn needed_audio() -> usize {
    let c = whole();
    let voicevox = FakeVoicevox::start(Behavior::default());
    explain(&c.0, &["--export", "--url", &voicevox.url()]);
    voicevox.texts().len()
}

#[test]
fn ac_0019_41_zip_without_voicevox() {
    let c = whole();
    let out = explain(&c.0, &["--export", "--url", NO_VOICEVOX]);
    assert!(out.stderr.contains(&format!("エラー：音声を {} 件作れませんでした", needed_audio())));
    assert_eq!(out.code, 1);
    assert!(exported(&c.0, ZIP).contains_key("資料/index.html"));
}

#[test]
fn ac_0019_42_without_voice() {
    let c = with_demo();
    c.0.write("demo/audio/product/0123456789abcdef.mp3", "デモの音声");
    let tools = only_git().runtime("podman").runtime("docker").curl();
    let voicevox = FakeVoicevox::start(Behavior::default());
    let out = explain_with(&c.0, &tools, &["--export", "--no-voice", "--url", &voicevox.url()]);
    assert_eq!(out.code, 0);
    let files = exported(&c.0, ZIP);
    assert!(audio_names(&files).is_empty());
    assert_eq!(files["資料/demo/audio/product/0123456789abcdef.mp3"], "デモの音声".as_bytes());
    assert!(voicevox.take().is_empty() && calls(&tools).is_empty());
}

#[test]
fn ac_0019_43_old_script_is_ignored() {
    let c = whole();
    c.0.write(".sdh/explain/field.yaml", "format: sdh/explain@1\nscenes: []\n");
    assert_eq!(explain(&c.0, &NO_VOICE).code, 0);
    let files = exported(&c.0, ZIP);
    assert!(files.keys().all(|name| !name.contains("explain")));
    assert!(files.values().all(|content| !String::from_utf8_lossy(content).contains("/explain/")));
    let status = run_sdh(c.0.path(), &["status"], &[]);
    println!("実際: sdh status={status:?}");
    assert_eq!(status.code, 0);
    assert!(!status.stdout.contains("台本") && !status.stderr.contains("台本"));
}

#[test]
fn ac_0019_62_arguments_and_ignore_file() {
    let c = whole();
    let out = explain(&c.0, &["--export", "field"]);
    assert!(out.stderr.contains("使い方: sdh explain"));
    assert_eq!((out.code, c.0.join(".sdh/explain").exists()), (2, false));
    assert_eq!(explain(&c.0, &NO_VOICE).code, 0);
    let ignore = c.0.read(".sdh/explain/export/.gitignore");
    println!("実際: .gitignore={ignore:?}");
    assert!(ignore.lines().any(|line| line == "*"));
}

/// 16 kHz・モノラルの、無音の WAV。format は、1 なら整数、3 なら浮動小数点数。length は音のバイト数。
fn wav(format: u16, bits: u16, length: u32) -> Vec<u8> {
    let bytes = bits / 8;
    let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".to_vec();
    wav.extend([format, 1].map(u16::to_le_bytes).concat());
    wav.extend([16000, 16000 * u32::from(bytes)].map(u32::to_le_bytes).concat());
    wav.extend([bytes, bits].map(u16::to_le_bytes).concat());
    wav.extend(b"data");
    wav.extend(length.to_le_bytes());
    wav.resize(wav.len() + length as usize, 0);
    wav
}

/// どの文にも同じ WAV を返す VOICEVOX の代わり。テストのプロセスが終わるまで動く。
fn voicevox_returning(wav: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().map(Result::unwrap) {
            let request = whole_request(&mut stream);
            let line = request.lines().next().unwrap_or_default();
            let body = if line.contains("/synthesis") { &wav[..] } else { b"\"0.26.1\"" };
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).and_then(|()| stream.write_all(body));
        }
    });
    url
}

/// 本文まで読んだ要求。読み残したまま閉じると、相手に応答が届かないことがある。
fn whole_request(stream: &mut TcpStream) -> String {
    let (mut request, mut chunk) = (vec![], [0; 8192]);
    loop {
        let length = stream.read(&mut chunk).unwrap_or_default();
        request.extend_from_slice(&chunk[..length]);
        let text = String::from_utf8_lossy(&request).into_owned();
        let body = text.split_once("\r\n\r\n").map(|(head, body)| {
            let declared = head.lines().find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:")?.trim().parse().ok());
            body.len() >= declared.unwrap_or(0)
        });
        if length == 0 || body == Some(true) {
            return text;
        }
    }
}

#[test]
fn ac_0019_63_wav_that_cannot_be_mp3() {
    let c = whole();
    let count = needed_audio();
    let out = explain(&c.0, &["--export", "--url", &voicevox_returning(wav(3, 32, 64000))]);
    let files = exported(&c.0, ZIP);
    let names = audio_names(&files);
    assert_eq!(names.len(), count);
    assert!(names.iter().all(|name| name.ends_with(".wav")));
    assert!(out.stderr.contains(&format!("注意：音声 {count} 件は MP3 にできなかったので、WAV のまま入れます")));
    assert_eq!(out.code, 0);
}

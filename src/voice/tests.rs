use super::*;
use crate::check::TempDir;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;

/// 偽の VOICEVOX。version・audio_query・synthesis に答える。synthesis は、受け取った設定をそのまま返す。
/// audio_query は chunked で返す（読み方を確かめるため）。
fn fake_voicevox() -> Url {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
            let mut len = 0;
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap();
                if h == "\r\n" || h.is_empty() {
                    break;
                }
                if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let path = first.split_whitespace().nth(1).unwrap_or("").to_string();
            let resp: Vec<u8> = if path == "/version" {
                b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\n\"0.26.1\"".to_vec()
            } else if path.starts_with("/audio_query?speaker=3&text=") {
                let text = path.split("text=").nth(1).unwrap();
                let j = format!("{{\"speedScale\":1.0,\"kana\":\"ア'/\\u30a4\",\"echo\":\"{text}\"}}");
                let (a, b) = j.split_at(5);
                format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{a}\r\n{:x}\r\n{b}\r\n0\r\n\r\n", a.len(), b.len()).into_bytes()
            } else if path == "/synthesis?speaker=3" {
                let mut v = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).into_bytes();
                v.extend_from_slice(&body);
                v
            } else {
                b"HTTP/1.1 422 Unprocessable\r\nContent-Length: 2\r\n\r\nNG".to_vec()
            };
            let _ = s.write_all(&resp);
        }
    });
    Url::parse(&format!("http://127.0.0.1:{port}")).unwrap()
}

fn job(audio: &str, speaker: &str, say: &str) -> VoiceJob {
    VoiceJob { audio: audio.into(), speaker: speaker.into(), speed: 1.25, text: "字幕".into(), say: say.into(), mood: String::new() }
}

#[test]
fn urls() {
    assert_eq!(Url::parse("http://127.0.0.1:50021").unwrap(), Url { host: "127.0.0.1".into(), port: 50021, base: "".into() });
    let u = Url::parse("http://host.docker.internal:50021/vv/").unwrap();
    assert_eq!((u.host.as_str(), u.port, u.base.as_str(), u.is_local()), ("host.docker.internal", 50021, "/vv", false));
    let u = Url::parse("http://[::1]:8080").unwrap();
    assert_eq!((u.host.as_str(), u.port, u.is_local()), ("::1", 8080, true));
    assert_eq!(u.to_string(), "http://[::1]:8080");
    assert_eq!(Url::parse("http://localhost").unwrap().port, 80);
    assert!(Url::parse("https://localhost").is_err());
    assert!(Url::parse("http://:1").is_err());
}

#[test]
fn query_values() {
    assert_eq!(encode("a b/あ"), "a%20b%2F%E3%81%82");
    assert_eq!(set_speed("{\"speedScale\": 1.0,\"x\":1}", 1.1), "{\"speedScale\":1.1,\"x\":1}");
    assert_eq!(kana("{\"kana\":\"コ'/\\u30F3\\\"\"}"), "コ'/ン\"");
    assert_eq!(kana("{}"), "");
}

#[test]
fn makes_audio_and_kana() {
    let u = fake_voicevox();
    assert_eq!(version(&u).as_deref(), Some("0.26.1"));
    let d = TempDir::new("sdh-voice").unwrap();
    let jobs = [job("audio/001.wav", "3", "あ い"), job("audio/002.wav", "", "x"), job("audio/003.wav", "9", "y")];
    let (mut out, mut log) = (Vec::new(), Vec::new());

    // 読み（カナ）：ファイルは作らない
    assert_eq!(kana_list(&u, &jobs[..1], &mut out, &mut log), 0);
    assert_eq!(String::from_utf8_lossy(&out), "あ い\n\tア'/イ\n");
    assert!(!d.path().join("audio/001.wav").exists());

    // 作る：話者が無い・VOICEVOX が断る、は失敗として数え、ほかは作る
    assert_eq!(make_missing(&u, &jobs, d.path(), &mut log), 2);
    let wav = std::fs::read_to_string(d.path().join("audio/001.wav")).unwrap();
    assert!(wav.contains("\"speedScale\":1.25"), "{wav}");
    assert!(wav.contains("%E3%81%82%20%E3%81%84"), "読み上げる文が送られていない：{wav}");
    assert!(!d.path().join("audio/003.wav").exists());
    assert_eq!(std::fs::read_dir(d.path().join("audio")).unwrap().count(), 1, "作りかけのファイルが残っている");
    let l = String::from_utf8_lossy(&log);
    assert!(l.contains("speaker") && l.contains("422"), "{l}");

    // あるファイルは作り直さない
    std::fs::write(d.path().join("audio/001.wav"), "old").unwrap();
    make_missing(&u, &jobs[..1], d.path(), &mut log);
    assert_eq!(std::fs::read_to_string(d.path().join("audio/001.wav")).unwrap(), "old");
}

#[test]
fn does_not_start_outside_this_pc() {
    // 届かない、この PC の外の URL では、コンテナを起動しない（実行環境を探す前に止まる）
    let u = Url { host: "unreachable.invalid".into(), port: 1, base: String::new() };
    let mut log = Vec::new();
    let e = ensure(&u, false, "no-such-runtime", Duration::from_secs(1), &mut log).unwrap_err();
    assert!(e.contains("この PC の外"), "{e}");
    assert!(log.is_empty());
}

#[test]
fn reports_a_failing_runtime() {
    // 届かない、この PC の URL で、実行環境が動かなければ、その旨を返す
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    let u = Url { host: "127.0.0.1".into(), port, base: String::new() };
    let mut log = Vec::new();
    let e = ensure(&u, true, "sdh-no-such-runtime", Duration::from_secs(1), &mut log).unwrap_err();
    assert!(e.contains("実行できません"), "{e}");
}

#[test]
fn http_responses() {
    let r = parse_response(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabcdef").unwrap();
    assert_eq!((r.status, r.body.as_slice()), (200, &b"abc"[..]));
    let r = parse_response(b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n3;x=1\r\nabc\r\n2\r\nde\r\n0\r\n\r\n").unwrap();
    assert_eq!(r.body, b"abcde");
    assert!(parse_response(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc").is_err());
    assert!(parse_response(b"garbage").is_err());
}

#[test]
fn candidates_look_for_the_host_only_when_not_given() {
    let u = Url::parse(DEFAULT_URL).unwrap();
    // 指定された URL は、それだけを使う
    assert_eq!(candidates(&u, false), vec![u.clone()]);
    // 指定されていなければ、この PC を先に試し、ホストを指す名前（引けるものだけ）を後に試す
    let c = candidates(&u, true);
    assert_eq!(c[0], u);
    assert!(c[1..].iter().all(|x| HOST_ALIASES.contains(&x.host.as_str()) && x.port == u.port), "{c:?}");
    // この PC の外の URL では、ホストを指す名前を足さない
    let far = Url::parse("http://example.invalid:50021").unwrap();
    assert_eq!(candidates(&far, true), vec![far.clone()]);
}

#[test]
fn finds_the_first_reachable_place() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let dead = Url { host: "127.0.0.1".into(), port: l.local_addr().unwrap().port(), base: String::new() };
    drop(l);
    let live = fake_voicevox();
    let (url, v) = find(&[dead, live.clone()]).unwrap();
    assert_eq!((url, v.as_str()), (live, "0.26.1"));
}

#[cfg(unix)]
#[test]
fn runtime_commands_do_not_hang() {
    // 返らないコマンドは、時間を区切って止め、エラーにする
    let mut log = Vec::new();
    let e = run_rt("sleep", &["30"], Duration::from_secs(1), &mut log).unwrap_err();
    assert!(e.contains("終わらない"), "{e}");
    // 終われば、成否と標準エラー出力を返す
    let (ok, err) = run_rt("sh", &["-c", "echo oops >&2; exit 3"], Duration::from_secs(10), &mut log).unwrap();
    assert!(!ok);
    assert_eq!(err, "oops");
}

/// 字幕に、本文の英字の語の読みをカタカナで書いたものがあれば警告する（英字のまま書いてあれば言わない）。
#[test]
fn finds_kana_written_in_subtitles() {
    let rd = vec![(".koya".to_string(), "ド'ットコ/ヤ".to_string()), ("rm".to_string(), "アールエ'ム".to_string()), ("go".to_string(), "ゴ'ー".to_string())];
    let w = kana_leaks(&rd, &[(0, "ドットコヤを探します".to_string()), (1, ".koya を探します（ドットコヤ）".to_string()), (2, "アールエムで消します".to_string()), (3, "ゴーで書きます".to_string())]);
    assert_eq!(w.len(), 2, "{w:?}");
    assert!(w[0].starts_with("steps の 1 番目") && w[0].contains("「.koya」"));
    assert!(w[1].starts_with("steps の 3 番目") && w[1].contains("「rm」"));
}

// 気分：四国めたん・ずんだもんは、気分でスタイルを替える（どのスタイルの番号からでも）。知らない声はそのまま。
#[test]
fn mood_picks_style() {
    assert_eq!(styled_speaker("2", "bright"), "0");
    assert_eq!(styled_speaker("0", "strong"), "6");
    assert_eq!(styled_speaker("2", ""), "2");
    assert_eq!(styled_speaker("3", "worried"), "76");
    assert_eq!(styled_speaker("14", "bright"), "14");
    assert!(valid_mood("") && valid_mood("gentle") && !valid_mood("angry"));
}

// 気分の抑揚：ふつうでも抑揚を既定より強くし、速さには気分の倍率を掛ける。
#[test]
fn mood_sets_intonation() {
    let q = r#"{"speedScale":1.0,"pitchScale":0.0,"intonationScale":1.0,"outputSamplingRate":24000}"#;
    let n = apply_tone(q, "", 1.1);
    assert!(n.contains(r#""intonationScale":1.3"#) && n.contains(r#""speedScale":1.1"#), "{n}");
    let w = apply_tone(q, "worried", 1.0);
    assert!(w.contains(r#""pitchScale":-0.04"#) && w.contains(r#""speedScale":0.94"#), "{w}");
}

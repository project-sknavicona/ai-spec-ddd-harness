//! sdh explain --export。サーバーで見るのと同じページ（仕様の全体像・全体解説・要チェック項目）を、
//! 音声ごと 1 つの zip にまとめる。展開して index.html を開けば、サーバーも VOICEVOX も無しで読める（別の PC へ持ち出せる）。
//!
//! - 中身：`sdh-explain/index.html`（一覧）・`b/<工程成果物>.html`（全体解説）・`c/<工程成果物>.html`（要チェック項目）・
//!   `audio/*.wav`（音声）・`はじめに.txt`。立ち絵はページに埋め込む。
//! - ページは、サーバーの作るものをそのまま使い、サーバーの場所を指すリンク（`/b/…`・`/audio/…` など）を、
//!   ファイルの場所を指す相対のリンクに置き換える。ファイル名は、工程成果物の `:` を `-` にする（`:` は URL の区切りと読まれ、
//!   Windows ではファイル名に使えないため）。
//! - 音声は、書き出す前にまとめて作る（作れなければ、その旨を出して、字幕だけで進むページにする）。

use std::collections::BTreeSet;

use super::*;

/// zip の中の、いちばん上のフォルダー。
const TOP: &str = "sdh-explain";

/// ファイル名にする工程成果物の名前。
fn file_name(bundle: &str) -> String {
    show::url_path(&bundle.replace(':', "-"))
}

/// サーバーの場所を指すリンクを、ファイルの場所を指す相対のリンクに置き換える。up はページの置き場所から一番上までの `../`。
fn relink(html: &str, bundles: &[String], up: &str) -> String {
    let mut h = html.replace("href=\"/\"", &format!("href=\"{up}index.html\"")).replace("\"/audio/", &format!("\"{up}audio/"));
    for b in bundles {
        let (p, f) = (show::url_path(b), file_name(b));
        for (kind, end) in [("b", "\""), ("b", "#"), ("c", "\""), ("c", "#")] {
            h = h.replace(&format!("href=\"/{kind}/{p}{end}"), &format!("href=\"{up}{kind}/{f}.html{end}"));
        }
    }
    h
}

/// 立ち絵を、ページに埋め込む（ファイルの拡張子が無いと、ブラウザーが画像として読まないことがあるため）。
fn embed_images(st: &State, html: &str, bundle: &str, e: &show::Explain) -> String {
    let mut h = html.to_string();
    for (who, v) in &e.voices {
        if v.image.is_empty() {
            continue;
        }
        let src = format!("src=\"/img/{}/{}\"", show::url_path(bundle), show::url_path(who));
        if let Some((ctype, bytes)) = image(st, &format!("{bundle}/{who}")) {
            h = h.replace(&src, &format!("src=\"data:{ctype};base64,{}\"", base64(&bytes)));
        }
    }
    h
}

/// 書き出す。返すのは、zip に入れたページの数と、作れなかった音声の数。
pub fn export(cfg: Config, out: &Path, log: &mut dyn Write) -> Result<(usize, usize), String> {
    let s = spec::load(&cfg.root).map_err(|e| e.to_string())?.0;
    let bundles = signoff::all_bundles(&s);
    let mut jobs = vec![];
    for b in &bundles {
        if let ScriptState::Ok(e) = show::script_state(&s, b) {
            jobs.extend(show::voice_jobs(&e));
        }
    }
    let dir = explain_dir(&cfg.root);
    // 音声を作る（足りない分だけ）。作れなければ、字幕だけで進むページにする
    let missing: Vec<VoiceJob> = jobs.iter().filter(|j| !dir.join(&j.audio).is_file()).cloned().collect();
    let mut vv: Option<Result<voice::Url, (Instant, String)>> = None;
    let mut fail = 0;
    if !missing.is_empty() {
        match voice::ensure(&cfg.url, cfg.auto, &cfg.runtime, cfg.wait, log) {
            Ok(r) => {
                let _ = writeln!(log, "VOICEVOX {}（{}）。音声を {} 件作ります", r.version, r.url, missing.len());
                ignore_audio(&dir);
                fail = voice::make_missing(&r.url, &missing, &dir, log);
                if let Some(rt) = r.started
                    && voice::stop(&rt)
                {
                    let _ = writeln!(log, "起動した VOICEVOX を止めました");
                }
                vv = Some(Ok(r.url));
            }
            Err(e) => {
                let _ = writeln!(log, "エラー：{e}（音声の無いセリフは、字幕だけで進みます）");
                fail = missing.len();
                vv = Some(Err((Instant::now(), e)));
            }
        }
    }
    // ページを作る（サーバーと同じ作り方）
    let (tx, _rx) = mpsc::channel();
    let st = State { cfg, vv: Mutex::new(vv), jobs: Mutex::new(BTreeMap::new()), making: Mutex::new(()), started: Mutex::new(None), last_made: Mutex::new(Instant::now()), log: tx };
    let note = "書き出した時点の内容です（sdh explain --export）。";
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    files.push((format!("{TOP}/index.html"), relink(&show::with_notice(&index(&st), note), &bundles, "").into_bytes()));
    let mut audio: BTreeSet<String> = BTreeSet::new();
    for b in &bundles {
        let f = file_name(b);
        let (_, mut page) = bundle_page(&st, b);
        if let ScriptState::Ok(e) = show::script_state(&s, b) {
            page = embed_images(&st, &page, b, &e);
            audio.extend(show::voice_jobs(&e).into_iter().map(|j| j.audio));
        }
        files.push((format!("{TOP}/b/{f}.html"), relink(&page, &bundles, "../").into_bytes()));
        let (_, checks) = checks_page(&st, b);
        files.push((format!("{TOP}/c/{f}.html"), relink(&checks, &bundles, "../").into_bytes()));
    }
    let pages = files.len();
    for a in &audio {
        // 作れなかった音声は入れない（ページは字幕だけで進む）
        if let Ok(b) = std::fs::read(dir.join(a)) {
            files.push((format!("{TOP}/{a}"), b));
        }
    }
    files.push((
        format!("{TOP}/はじめに.txt"),
        "index.html をブラウザーで開いてください（ダブルクリック）。\r\n仕様の全体像の一覧から、工程成果物ごとの全体解説（音声付き）と要チェック項目を読めます。\r\nサーバーや VOICEVOX は要りません。\r\n".as_bytes().to_vec(),
    ));
    if let Some(d) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d).map_err(|e| format!("{} を作れません：{e}", d.display()))?;
    }
    write_zip(out, &files).map_err(|e| format!("{} に書けません：{e}", out.display()))?;
    Ok((pages, fail))
}

/// 圧縮しない zip（stored）を書く。名前は UTF-8 と印を付ける（日本語の名前のため）。
fn write_zip(out: &Path, files: &[(String, Vec<u8>)]) -> std::io::Result<()> {
    let tmp = out.with_extension("zip.part");
    let mut w = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
    let mut central = Vec::new();
    let mut offset: u64 = 0;
    let too_big = || std::io::Error::other("4 GB を超えるので、zip にできません");
    for (name, data) in files {
        let crc = crc32(data);
        let size = u32::try_from(data.len()).map_err(|_| too_big())?;
        let off = u32::try_from(offset).map_err(|_| too_big())?;
        let n = name.as_bytes();
        // ローカルファイルヘッダー
        let mut h = Vec::new();
        h.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        h.extend_from_slice(&20u16.to_le_bytes()); // 展開に要る版
        h.extend_from_slice(&0x0800u16.to_le_bytes()); // 名前は UTF-8
        h.extend_from_slice(&0u16.to_le_bytes()); // 圧縮しない
        h.extend_from_slice(&0u32.to_le_bytes()); // 時刻（使わない）
        h.extend_from_slice(&crc.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&(n.len() as u16).to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        h.extend_from_slice(n);
        w.write_all(&h)?;
        w.write_all(data)?;
        // 中央ディレクトリの項目
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(n.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0u8; 8]); // 拡張・注記の長さ、ディスク番号、内部属性
        central.extend_from_slice(&0u32.to_le_bytes()); // 外部属性
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(n);
        offset += (h.len() + data.len()) as u64;
    }
    let cd_off = u32::try_from(offset).map_err(|_| too_big())?;
    w.write_all(&central)?;
    let count = u16::try_from(files.len()).map_err(|_| std::io::Error::other("ファイルが多すぎます"))?;
    let mut end = Vec::new();
    end.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    end.extend_from_slice(&[0u8; 4]);
    end.extend_from_slice(&count.to_le_bytes());
    end.extend_from_slice(&count.to_le_bytes());
    end.extend_from_slice(&(central.len() as u32).to_le_bytes());
    end.extend_from_slice(&cd_off.to_le_bytes());
    end.extend_from_slice(&0u16.to_le_bytes());
    w.write_all(&end)?;
    w.flush()?;
    drop(w);
    std::fs::rename(&tmp, out)
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *t = c;
    }
    let mut crc = !0u32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            o.push(if i <= c.len() { A[(n >> shift & 63) as usize] as char } else { '=' });
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums_and_base64() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
    }

    #[test]
    fn links_point_to_files() {
        let bundles = vec!["field".to_string(), "feature:FEAT-0001".to_string()];
        let h = "<a href=\"/\">x</a><a href=\"/b/feature:FEAT-0001\">y</a><a href=\"/b/field#s1\">z</a><a href=\"/c/field\">c</a>{\"a\":\"/audio/0.wav\"}";
        let r = relink(h, &bundles, "../");
        assert_eq!(r, "<a href=\"../index.html\">x</a><a href=\"../b/feature-FEAT-0001.html\">y</a><a href=\"../b/field.html#s1\">z</a><a href=\"../c/field.html\">c</a>{\"a\":\"../audio/0.wav\"}");
    }

    #[test]
    fn writes_a_zip_that_unzip_reads() {
        let d = crate::check::TempDir::new("sdh-export-").unwrap();
        let p = d.path().join("a.zip");
        write_zip(&p, &[("t/はじめに.txt".into(), b"hello".to_vec()), ("t/b/x.html".into(), b"<p>".to_vec())]).unwrap();
        let b = std::fs::read(&p).unwrap();
        assert_eq!(&b[..4], b"PK\x03\x04");
        assert!(b.windows(4).any(|w| w == b"PK\x05\x06"));
        // unzip があれば、実際に読めることも確かめる
        if std::process::Command::new("unzip").arg("-v").output().is_ok() {
            let o = std::process::Command::new("unzip").arg("-t").arg(&p).output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
        }
    }
}

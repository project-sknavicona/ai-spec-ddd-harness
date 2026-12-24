//! sdh explain --export。サーバーで見るのと同じページ（仕様の全体像・全体解説・要チェック項目）を、
//! 音声ごと 1 つの zip にまとめる。展開して index.html を開けば、サーバーも VOICEVOX も無しで読める（別の PC へ持ち出せる）。
//!
//! - 中身：`sdh-explain/index.html`（一覧）・`decisions.html`（要判断事項の一覧）・`map.html`（資料の案内）・`visual.html`（AI の目視）・
//!   `design/<工程成果物>.html`（概要）・`fulltext/<工程成果物>--<鍵>.html`（全文）・`source/<工程成果物>.html`（原文）・
//!   `changes/<変更要求>.html`（変更要求の解説）・`checks/<工程成果物>.html`（要チェック項目）・`adr/<ID>.html`（設計判断の記録）・
//!   `audio/*.mp3`（音声。sdh の中で MP3 にする。できなかったものだけ `audio/*.wav`）・`はじめに.txt`。立ち絵はページに埋め込む。
//! - ページは、サーバーの作るものをそのまま使い、サーバーの場所を指すリンク（`/b/…`・`/audio/…` など）を、
//!   ファイルの場所を指す相対のリンクに置き換える。ファイル名は、工程成果物の `:` を `-` にする（`:` は URL の区切りと読まれ、
//!   Windows ではファイル名に使えないため）。
//! - 音声は、書き出す前にまとめて作る（作れなければ、その旨を出して、字幕だけで進むページにする）。

use std::collections::{BTreeMap, BTreeSet};

use super::*;

/// zip の中の、いちばん上のフォルダー。
/// 書き出しの中身を入れるフォルダー（zip の一番上には、ここへ案内する「はじめに開く.html」だけを置く）
const TOP: &str = "資料";
/// zip の一番上に置く、最初に開くファイル
const START: &str = "はじめに開く.html";

/// サーバーの場所の頭（1 文字）を、zip の中のフォルダー名（中身が分かる名前）にする。
fn folder(kind: &str) -> &'static str {
    match kind {
        "b" => "changes",  // 変更要求の解説
        "c" => "checks",   // 要チェック項目
        "d" => "fulltext", // 全文（詳細）
        "r" => "source",   // 原文
        "s" => "design",   // 概要
        "a" => "adr",      // 設計判断の記録
        "e" => "explain",  // 審査・承認が済んだ工程の解説
        _ => unreachable!("不明なパスの接頭辞：{kind}"),
    }
}

/// zip の中の一番上に置くページのファイル名。
const DECISIONS: &str = "decisions.html"; // 要判断事項の一覧（全工程で 1 つ）
const MAP: &str = "map.html"; // 資料の案内
const VISUAL: &str = "visual.html"; // AI の目視の結果
const SPEC: &str = "spec.html"; // 設計資料の一覧（今までの「仕様の全体像」）
const DEMO: &str = "demo.html"; // デモの一覧と再生

/// ファイル名にする工程成果物の名前。
fn file_name(bundle: &str) -> String {
    show::url_path(&bundle.replace(':', "-"))
}

/// サーバーの場所を指すリンクを、ファイルの場所を指す相対のリンクに置き換える。up はページの置き場所から一番上までの `../`。
/// parts は工程成果物ごとの詳細のページの鍵（詳細のページは `d/<工程成果物>--<鍵>.html`）。
fn relink(html: &str, bundles: &[String], parts: &BTreeMap<String, Vec<String>>, up: &str) -> String {
    // 設計資料のページ（今までのページ）は、上に入口へ戻る帯を付け、「仕様の全体像」を設計資料の一覧へ向ける（サーバーと同じ）
    let html = &if html.contains("<body") { portal::decorate(html) } else { html.to_string() };
    let html = &show::sheet_links(html, bundles);
    // 入口・ストーリー・設計資料の一覧・デモ
    let mut h = html
        .replace("href=\"/spec/\"", &format!("href=\"{up}{SPEC}\""))
        .replace("href=\"/spec/#", &format!("href=\"{up}{SPEC}#"))
        .replace("href=\"/st/\"", &format!("href=\"{up}stories/index.html\""))
        .replace("href=\"/demo/\"", &format!("href=\"{up}{DEMO}\""))
        .replace("href=\"/demo/#", &format!("href=\"{up}{DEMO}#"))
        .replace("src=\"/demo/", &format!("src=\"{up}demo/"))
        .replace("data-src=\"/demo/", &format!("data-src=\"{up}demo/"))
        .replace("data-src0=\"/demo/", &format!("data-src0=\"{up}demo/"));
    h = regex::Regex::new(r#"href="/st/([^"/]+)""#).expect("正規表現").replace_all(&h, format!("href=\"{up}stories/$1.html\"").as_str()).into_owned();
    h = h.replace("href=\"/\"", &format!("href=\"{up}index.html\"")).replace("\"/audio/", &format!("\"{up}audio/"));
    h = h.replace("data-idx=\"/search.js\"", &format!("data-idx=\"{up}search.js\""));
    // AI の目視の結果・資料の案内・要判断事項の一覧（一番上のファイル）
    h = h.replace("href=\"/v/\"", &format!("href=\"{up}{VISUAL}\"")).replace("href=\"/m/\"", &format!("href=\"{up}{MAP}\"")).replace("href=\"/j/\"", &format!("href=\"{up}{DECISIONS}\"")).replace("href=\"/j/#", &format!("href=\"{up}{DECISIONS}#")).replace("href=\"/#", &format!("href=\"{up}index.html#"));
    // 全文の入口（/s/<工程>#design-full）と、図の要素を指す行き先（#k=…）は、下の置き換えで s/<工程>.html#… になる
    h = regex::Regex::new(r#"href="/a/(ADR-[0-9]+(?:-[A-Z][A-Z0-9]*)*)""#).expect("正規表現").replace_all(&h, format!("href=\"{up}{}/$1.html\"", folder("a")).as_str()).into_owned();
    for b in bundles {
        let (p, f) = (show::url_path(b), file_name(b));
        for (kind, end) in [("b", "\""), ("b", "#"), ("c", "\""), ("c", "#"), ("r", "\""), ("r", "#"), ("s", "\""), ("s", "#"), ("e", "\"")] {
            h = h.replace(&format!("href=\"/{kind}/{p}{end}"), &format!("href=\"{up}{}/{f}.html{end}", folder(kind)));
        }
        // 全文の入口（/d/<工程>/）は、最初の部分のページへ
        if let Some(k) = parts.get(b).and_then(|v| v.first()) {
            h = h.replace(&format!("href=\"/d/{p}/\""), &format!("href=\"{up}{}/{f}--{}.html\"", folder("d"), file_name(k)));
        }
        for k in parts.get(b).into_iter().flatten() {
            let kp = show::url_path(k);
            for end in ["\"", "#"] {
                h = h.replace(&format!("href=\"/d/{p}/{kp}{end}"), &format!("href=\"{up}{}/{f}--{}.html{end}", folder("d"), file_name(k)));
            }
        }
    }
    // まだ作っていない工程などへのリンクは、zip の中に行き先が無いので、文字だけにする
    static LEFT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r#"(<a\b[^>]*?)\shref="/(?:s|b|r|d|c|e)/[^"]*""#).expect("正規表現"));
    LEFT.replace_all(&h, "$1").into_owned()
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
/// `no_voice`：解説と図の読み上げの音声を作らない・入れない（デモの音声は `sdh demo` が作ったものをそのまま入れる）。
pub fn export(cfg: Config, no_voice: bool, out: &Path, log: &mut dyn Write) -> Result<(usize, usize), String> {
    let s = spec::load(&cfg.root).map_err(|e| e.to_string())?.0;
    let bundles = signoff::all_bundles(&s);
    let mut jobs = vec![];
    for b in &bundles {
        if let ScriptState::Ok(e) = show::script_state(&s, b) {
            jobs.extend(show::voice_jobs(&e));
        }
    }
    let dir = explain_dir(&cfg.root);
    // 詳細のページの鍵
    let mut parts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for b in &bundles {
        if let Ok(v) = show::build(&s, b) {
            parts.insert(b.clone(), show::detail_parts(&s, &v).into_iter().map(|(k, _)| k).collect());
        }
    }
    let (tx, _rx) = mpsc::channel();
    let st = State { cfg, vv: Mutex::new(None), jobs: Mutex::new(BTreeMap::new()), making: Mutex::new(()), started: Mutex::new(None), last_made: Mutex::new(Instant::now()), log: tx };
    let cfg = &st.cfg;
    // 図の読み上げの音声（ページの中の data-a）。台本の音声と同じ VOICEVOX の起動で作るため、先にページから集める
    let mut fig_map: BTreeMap<String, VoiceJob> = BTreeMap::new();
    {
        let mut htmls = vec![index(&st), show::render_map(&s), portal::stories_page(&s), portal::demo_page(&s)];
        for story in &s.stories {
            htmls.push(portal::story_page(&s, &st.cfg.version, &story.value.id).1);
        }
        for b in &bundles {
            htmls.push(bundle_page(&st, b).1);
            htmls.push(design_page(&st, b).1);
            for k in parts.get(b).into_iter().flatten() {
                htmls.push(detail_page(&st, b, k).1);
            }
        }
        for h in &htmls {
            for j in show::fig_jobs(h) {
                fig_map.entry(j.audio.clone()).or_insert(j);
            }
        }
    }
    let script_audio: BTreeSet<String> = jobs.iter().map(|j| j.audio.clone()).collect();
    let fig: Vec<VoiceJob> = fig_map.into_values().filter(|j| !script_audio.contains(&j.audio)).collect();
    // 音声を作る（足りない分だけ）。作れなければ、字幕だけで進むページにする
    let fig = if no_voice { vec![] } else { fig };
    let missing: Vec<VoiceJob> = if no_voice { vec![] } else { jobs.iter().chain(fig.iter()).filter(|j| !dir.join(&j.audio).is_file()).cloned().collect() };
    if no_voice {
        let _ = writeln!(log, "解説と図の読み上げの音声は入れません（デモの音声は入れます）");
    }
    let mut vv: Option<Result<voice::Url, (Instant, String)>> = no_voice.then(|| Err((Instant::now(), "音声を入れずに書き出しました".to_string())));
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
                    let _ = writeln!(log, "起動した VOICEVOX を停止しました");
                }
                vv = Some(Ok(r.url));
                let _ = writeln!(log, "（台本の音声と、図の読み上げの音声 {} 件を含む）", fig.len());
            }
            Err(e) => {
                let _ = writeln!(log, "エラー：{e}（音声の無いセリフは、字幕だけで進みます）");
                fail = missing.len();
                vv = Some(Err((Instant::now(), e)));
            }
        }
    }
    // ページを作る（サーバーと同じ作り方）
    *st.vv.lock().unwrap_or_else(|e| e.into_inner()) = vv;
    // 読む人に要るのは「いつの資料か」だけ（コマンドの名前や、作る側の情報は出さない）
    let today = crate::util::now_rfc3339();
    let note = format!("{} 時点の資料です。", jp_date(&today));
    let note = note.as_str();
    // 書き出す音声。MP3 にして小さくする（WAV のままだと、解説 40 分で 100 MB を超えるため）。外のコマンドは使わない
    let mut audio: BTreeSet<String> = BTreeSet::new();
    for b in &bundles {
        if !no_voice && let ScriptState::Ok(e) = show::script_state(&s, b) {
            audio.extend(show::voice_jobs(&e).into_iter().map(|j| j.audio));
        }
    }
    let fig_audio: Vec<String> = fig.iter().map(|j| j.audio.clone()).collect();
    let mut mp3s = to_mp3_all(&dir, audio.iter().chain(fig_audio.iter()).cloned().collect());
    let mut sounds: Vec<(String, Vec<u8>)> = vec![];
    let mut renamed: Vec<(String, String)> = vec![];
    for a in &audio {
        if let Some(b) = mp3s.remove(a) {
            let m = a.replace(".wav", ".mp3");
            renamed.push((a.clone(), m.clone()));
            sounds.push((format!("{TOP}/{m}"), b));
            continue;
        }
        // 作れなかった音声は入れない（ページは字幕だけで進む）
        if let Ok(b) = std::fs::read(dir.join(a)) {
            sounds.push((format!("{TOP}/{a}"), b));
        }
    }
    // 音声の名前（audio/<16 桁>.wav）は、ページの中で、属性（"/audio/…"・"audio/…"）にも、台本の JSON（\"/audio/…\"）にも出る。
    // 名前は中身のハッシュ値で重ならないので、前後を見ずに置き換える
    let rename = |h: String| -> String { renamed.iter().fold(h, |h, (w, m)| h.replace(w.as_str(), m)) };
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    // 最初のページ（ストーリー・設計資料・デモ）、ストーリー、デモ
    files.push((format!("{TOP}/index.html"), relink(&show::with_notice(&portal::top_page(&s), note), &bundles, &parts, "").into_bytes()));
    files.push((format!("{TOP}/{SPEC}"), relink(&show::with_notice(&index(&st), note), &bundles, &parts, "").into_bytes()));
    files.push((format!("{TOP}/stories/index.html"), relink(&portal::stories_page(&s), &bundles, &parts, "../").into_bytes()));
    for story in &s.stories {
        let id = &story.value.id;
        files.push((format!("{TOP}/stories/{}.html", show::url_path(id)), relink(&portal::story_page(&s, &cfg.version, id).1, &bundles, &parts, "../").into_bytes()));
    }
    files.push((format!("{TOP}/{DEMO}"), relink(&portal::demo_page(&s), &bundles, &parts, "").into_bytes()));
    for rel in portal::demo_files(&cfg.root) {
        if let Some((_, b)) = portal::demo_file(&cfg.root, &rel) {
            files.push((format!("{TOP}/demo/{rel}"), b));
        }
    }
    // 要判断事項の一覧（全工程で 1 つ）。変更要求の解説は、工程ごとに b/ に置く
    let mut sections: Vec<(String, String)> = vec![];
    for b in &bundles {
        let f = file_name(b);
        let (_, mut page) = bundle_page(&st, b);
        if let ScriptState::Ok(e) = show::script_state(&s, b) {
            page = embed_images(&st, &page, b, &e);
        }
        if !b.contains(':') {
            sections.push((b.clone(), page.clone()));
            // 済んだ工程の解説は、要判断事項の一覧から外れるので、別のページに入れる
            if let Some(mut h) = super::listen_page(&st, &s, b) {
                if let ScriptState::Ok(e) = show::script_state(&s, b) {
                    h = embed_images(&st, &h, b, &e);
                }
                files.push((format!("{TOP}/{}/{f}.html", folder("e")), rename(relink(&h, &bundles, &parts, "../")).into_bytes()));
            }
        } else {
            files.push((format!("{TOP}/{}/{f}.html", folder("b")), rename(relink(&page, &bundles, &parts, "../")).into_bytes()));
        }
        let (_, checks) = checks_page(&st, b);
        files.push((format!("{TOP}/{}/{f}.html", folder("c")), relink(&checks, &bundles, &parts, "../").into_bytes()));
        for k in parts.get(b).into_iter().flatten() {
            let (_, d) = detail_page(&st, b, k);
            files.push((format!("{TOP}/{}/{f}--{}.html", folder("d"), file_name(k)), relink(&d, &bundles, &parts, "../").into_bytes()));
        }
        let (_, r) = raw_page(&st, b);
        files.push((format!("{TOP}/{}/{f}.html", folder("r")), relink(&r, &bundles, &parts, "../").into_bytes()));
        if !b.starts_with("change:") {
            let (_, d) = design_page(&st, b);
            files.push((format!("{TOP}/{}/{f}.html", folder("s")), relink(&d, &bundles, &parts, "../").into_bytes()));
        }
    }
    // 設計判断の記録：仕様にあるものと、仕様の文が挙げているもの（無いものは「ありません」のページになる）
    let adrs = adr_ids(&s);
    for id in &adrs {
        files.push((format!("{TOP}/{}/{id}.html", folder("a")), relink(&show::render_adr(&s, id), &bundles, &parts, "../").into_bytes()));
    }
    files.push((format!("{TOP}/{VISUAL}"), relink(&show::render_visual(&st.cfg.root), &bundles, &parts, "").into_bytes()));
    files.push((format!("{TOP}/{MAP}"), relink(&show::render_map(&s), &bundles, &parts, "").into_bytes()));
    files.push((format!("{TOP}/{DECISIONS}"), rename(relink(&show::combine_sheets(&s, &sections), &bundles, &parts, "")).into_bytes()));
    // 横断検索の索引。行き先は、サーバーの場所を、一番上から見たファイルの場所に置き換える
    let search_js = {
        let mut es = vec![];
        for (u, h) in all_pages(&st) {
            let href = relink(&format!("<a href=\"{u}\">"), &bundles, &parts, "");
            let file = href.trim_start_matches("<a href=\"").trim_end_matches("\">").to_string();
            if file.starts_with('/') {
                continue;
            }
            es.extend(show::search_entries(&file, &h));
        }
        show::search_index_js(&es)
    };
    if no_voice {
        // 音声が無いので、図の「◉ 読み上げ」と声の名前を出さない（押しても何も鳴らないボタンを残さない）
        for (_, b) in files.iter_mut() {
            if let Ok(h) = std::str::from_utf8(b)
                && h.contains("class=\"ispk\"")
            {
                *b = h.replacen("</head>", "<style>.ispk,.icredit{display:none!important}</style></head>", 1).into_bytes();
            }
        }
    }
    let pages = files.len();
    files.push((format!("{TOP}/search.js"), search_js.into_bytes()));
    let mut fig_fail = 0;
    let mut fig_renamed: Vec<(String, String)> = vec![];
    for j in &fig {
        if let Some(b) = mp3s.remove(&j.audio) {
            let m = j.audio.replace(".wav", ".mp3");
            fig_renamed.push((j.audio.clone(), m.clone()));
            sounds.push((format!("{TOP}/{m}"), b));
        } else if let Ok(b) = std::fs::read(dir.join(&j.audio)) {
            sounds.push((format!("{TOP}/{}", j.audio), b));
        } else {
            fig_fail += 1;
        }
    }
    let as_wav = sounds.iter().filter(|(n, _)| n.ends_with(".wav")).count();
    if !renamed.is_empty() || !fig_renamed.is_empty() {
        let _ = writeln!(log, "音声 {} 件を MP3 にしました", renamed.len() + fig_renamed.len());
    }
    if as_wav > 0 {
        let _ = writeln!(log, "注意：音声 {as_wav} 件は MP3 にできなかったので、WAV のまま入れます");
    }
    if fig_fail > 0 {
        let _ = writeln!(log, "注意：図の読み上げの音声を {fig_fail} 件入れられませんでした（その説明は読み上げません）");
    }
    if !fig_renamed.is_empty() {
        for (_, b) in files.iter_mut() {
            if let Ok(h) = String::from_utf8(b.clone()) {
                let h2 = fig_renamed.iter().fold(h, |h, (w, m)| h.replace(w.as_str(), m));
                *b = h2.into_bytes();
            }
        }
    }
    // 資料の中の ID に、それが何かを短く説明するツールチップを付ける（デモの HTML は sdh demo が作ったまま入れる）
    for (p, b) in files.iter_mut() {
        if p.ends_with(".html") && !p.starts_with(&format!("{TOP}/demo/"))
            && let Ok(h) = String::from_utf8(b.clone())
        {
            *b = show::id_tips(&s, &h).into_bytes();
        }
    }
    files.extend(sounds);
    // zip の一番上：最初に開くファイルだけ（中身は「資料」フォルダーへ。開くと、資料の最初のページへ移る）
    files.push((
        START.to_string(),
        format!(
            "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><meta http-equiv=\"refresh\" content=\"0; url={TOP}/index.html\"><title>はじめに開く</title></head>\
<body style=\"font:16px/1.8 system-ui,sans-serif;padding:32px\"><p>資料を開いています。開かないときは、<a href=\"{TOP}/index.html\">ここを押してください</a>。</p></body></html>\n"
        )
        .into_bytes(),
    ));
    files.push((
        format!("{TOP}/はじめに.txt"),
        "ひとつ上のフォルダーにある「はじめに開く.html」を、ダブルクリックして開いてください。\r\n最初のページが、ブラウザーに表示されます。\r\n\r\nこのフォルダーのほかのファイルは、最初のページからたどって開けます。直接開く必要はありません。\r\n".as_bytes().to_vec(),
    ));
    if let Some(d) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(d).map_err(|e| format!("{} を作れません：{e}", d.display()))?;
    }
    write_zip(out, &files).map_err(|e| format!("{} に書けません：{e}", out.display()))?;
    Ok((pages, fail))
}

/// 音声をまとめて MP3 にする（CPU のコアの数だけ並べて）。MP3 にできたものだけを返す。
fn to_mp3_all(dir: &Path, wavs: BTreeSet<String>) -> BTreeMap<String, Vec<u8>> {
    let wavs: Vec<String> = wavs.into_iter().collect();
    let n = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 16);
    let chunk = wavs.len().div_ceil(n).max(1);
    std::thread::scope(|sc| {
        let hs: Vec<_> = wavs.chunks(chunk).map(|c| sc.spawn(move || c.iter().filter_map(|w| Some((w.clone(), to_mp3(dir, w)?))).collect::<Vec<_>>())).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    })
}

/// 音声を MP3 にする（作った MP3 は音声の隣に取っておき、次から使い回す）。できなければ None（WAV のまま入れる）。
fn to_mp3(dir: &Path, wav: &str) -> Option<Vec<u8>> {
    let out = dir.join(wav.replace(".wav", ".mp3"));
    if let Ok(b) = std::fs::read(&out) {
        return Some(b);
    }
    let src = dir.join(wav);
    if !src.is_file() {
        return None;
    }
    let mp3 = wav_to_mp3(&std::fs::read(&src).ok()?).ok()?;
    let tmp = out.with_extension("mp3.part");
    if std::fs::write(&tmp, &mp3).and_then(|_| std::fs::rename(&tmp, &out)).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    Some(mp3)
}

/// MP3 の速さ（kbps）。声だけなので、16 kHz・モノラルなら 48 kbps で十分に聞き取れる。
const MP3_KBPS: u32 = 48;

/// WAV（PCM の 16 ビット）を MP3（固定の速さ）にする。
pub(crate) fn wav_to_mp3(wav: &[u8]) -> Result<Vec<u8>, String> {
    if wav.len() < 12 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return Err("WAV ではありません".into());
    }
    let (mut fmt, mut data) = (None, None);
    let mut i = 12;
    while i + 8 <= wav.len() {
        let id = &wav[i..i + 4];
        let len = u32::from_le_bytes([wav[i + 4], wav[i + 5], wav[i + 6], wav[i + 7]]) as usize;
        let body = &wav[i + 8..(i + 8).saturating_add(len).min(wav.len())];
        match id {
            b"fmt " => fmt = Some(body),
            b"data" => data = Some(body),
            _ => {}
        }
        // チャンクは偶数のバイトにそろえて並ぶ
        i = i.saturating_add(8).saturating_add(len).saturating_add(len & 1);
    }
    let (Some(f), Some(d)) = (fmt, data) else { return Err("WAV に fmt か data がありません".into()) };
    if f.len() < 16 {
        return Err("WAV の fmt が短すぎます".into());
    }
    let format = u16::from_le_bytes([f[0], f[1]]);
    let channels = u16::from_le_bytes([f[2], f[3]]);
    let rate = u32::from_le_bytes([f[4], f[5], f[6], f[7]]);
    let bits = u16::from_le_bytes([f[14], f[15]]);
    if format != 1 || bits != 16 || channels == 0 {
        return Err(format!("16 ビットの PCM ではありません（形式 {format}・{bits} ビット・{channels} チャンネル）"));
    }
    let mut enc = rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig { bitrate_kbps: MP3_KBPS, vbr_quality: None });
    enc.push_pcm_s16le(d, channels, rate).map_err(|e| format!("MP3 にできません：{e:?}"))?;
    enc.finish();
    let mut out = Vec::with_capacity(d.len() / 8);
    while let Ok(p) = enc.next_packet() {
        out.extend_from_slice(&p);
    }
    if out.is_empty() {
        return Err("MP3 が空です".into());
    }
    Ok(out)
}

/// 「2026-12-22T…」を「2026 年 12 月 22 日」にする。
pub(crate) fn jp_date(rfc: &str) -> String {
    let d: Vec<&str> = rfc.get(..10).unwrap_or("").split('-').collect();
    match d.as_slice() {
        [y, m, d] => format!("{} 年 {} 月 {} 日", y, m.trim_start_matches('0'), d.trim_start_matches('0')),
        _ => rfc.to_string(),
    }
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

    /// 16 kHz・モノラル・16 ビットの WAV（VOICEVOX が返す形）。途中に余分なチャンクを入れる。
    fn sine_wav(secs: f32) -> Vec<u8> {
        let rate = 16_000u32;
        let pcm: Vec<u8> = (0..(rate as f32 * secs) as usize)
            .flat_map(|i| (((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 12_000.0) as i16).to_le_bytes())
            .collect();
        let mut w = b"RIFF\0\0\0\0WAVE".to_vec();
        w.extend(b"fmt \x10\0\0\0\x01\0\x01\0");
        w.extend(rate.to_le_bytes());
        w.extend((rate * 2).to_le_bytes());
        w.extend(b"\x02\0\x10\0LIST\x03\0\0\0abc\0data");
        w.extend((pcm.len() as u32).to_le_bytes());
        w.extend(&pcm);
        let n = (w.len() - 8) as u32;
        w[4..8].copy_from_slice(&n.to_le_bytes());
        w
    }

    #[test]
    fn wav_becomes_a_smaller_mp3_of_the_same_length() {
        let wav = sine_wav(3.0);
        let mp3 = wav_to_mp3(&wav).expect("MP3 にできる");
        assert!(mp3.len() * 4 < wav.len(), "小さくなる：{} → {}", wav.len(), mp3.len());
        // 読み戻すと、同じ速さ・ほぼ同じ長さ（3 秒）になる
        let mut d = rusty_mp3::Mp3Decoder::new();
        d.push(&mp3);
        d.flush();
        let (mut n, mut rate) = (0usize, 0u32);
        while let Ok(f) = d.next_frame() {
            rate = f.sample_rate;
            n += f.samples.len() / usize::from(f.channels.max(1));
        }
        assert_eq!(rate, 16_000);
        let secs = n as f64 / 16_000.0;
        assert!((2.9..3.2).contains(&secs), "長さ {secs} 秒");
        assert!(wav_to_mp3(b"RIFF\0\0\0\0WAVEdata").is_err());
        assert!(wav_to_mp3(b"not a wav").is_err());
    }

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
        let mut parts = BTreeMap::new();
        parts.insert("feature".to_string(), vec!["FEAT-0001".to_string(), "prev".to_string()]);
        let r = relink(h, &bundles, &parts, "../");
        assert_eq!(r, "<a href=\"../index.html\">x</a><a href=\"../changes/feature-FEAT-0001.html\">y</a><a href=\"../decisions.html#field--s1\">z</a><a href=\"../checks/field.html\">c</a>{\"a\":\"../audio/0.wav\"}");
        // 詳細と原文のページ
        let bundles = vec!["feature".to_string()];
        let r = relink("<a href=\"/d/feature/FEAT-0001#ac-AC-0001-01\">a</a><a href=\"/d/feature/prev\">p</a><a href=\"/r/feature\">r</a>", &bundles, &parts, "../");
        assert_eq!(r, "<a href=\"../fulltext/feature--FEAT-0001.html#ac-AC-0001-01\">a</a><a href=\"../fulltext/feature--prev.html\">p</a><a href=\"../source/feature.html\">r</a>");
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

//! zip に入れる図の読み上げの音声。書き出す前にまとめて作り、小さくするため MP3 にする。

use std::collections::BTreeMap;
use std::io::Write;

use super::audio_folder::{AudioFolder, mp3_name};
use super::voice;
use crate::showcase::domain::speech::Speech;
use crate::showcase::domain::voice_engine::{EngineRequest, VoiceEnvironment};

/// 同時に変換する数の上限。
const MOST_THREADS: usize = 16;

/// zip に入れる音声。
#[derive(Debug, Default)]
pub struct ExportedAudio {
    /// ファイル名と中身。元の名前の順
    pub files: Vec<(String, Vec<u8>)>,
    /// MP3 にしたものの、元の名前
    pub converted: Vec<String>,
    /// 無いので、入れられなかった数
    pub missing: usize,
}

/// 足りない音声を作り、作れなかった数を返す。起動した VOICEVOX は、作り終えたら停止する。
pub fn make_missing(
    folder: &AudioFolder,
    voices: &BTreeMap<String, Speech>,
    request: &EngineRequest,
    environment: &VoiceEnvironment,
    log: &mut dyn Write,
) -> usize {
    let missing: Vec<(&String, &Speech)> = voices.iter().filter(|(name, _)| !folder.has(name)).collect();
    if missing.is_empty() {
        return 0;
    }
    let ready = match voice::connect(request, environment, log) {
        Ok(ready) => ready,
        Err(reason) => {
            let _ = writeln!(log, "エラー：{reason}（図の説明は、読み上げずに文字だけで出します）");
            return missing.len();
        }
    };
    let _ = writeln!(log, "VOICEVOX {}（{}）。音声を {} 件作ります", ready.version, ready.url, missing.len());
    folder.exclude_from_git();
    let mut failed = 0;
    for (name, speech) in missing {
        let line = folder.make(&ready.url, name, speech).map_or_else(
            |reason| {
                failed += 1;
                reason
            },
            |()| format!("音声を作りました：audio/{name}"),
        );
        let _ = writeln!(log, "{line}");
    }
    if ready.started.is_some_and(|started| voice::stop(&started, environment)) {
        let _ = writeln!(log, "起動した VOICEVOX を停止しました");
    }
    failed
}

/// 作ってある音声を集める。MP3 にできないものは、WAV のまま入れる。
pub fn collect(folder: &AudioFolder, voices: &BTreeMap<String, Speech>) -> ExportedAudio {
    let names: Vec<&String> = voices.keys().collect();
    let mut audio = ExportedAudio::default();
    for (name, mp3) in names.iter().zip(all_mp3(folder, &names)) {
        if let Some(mp3) = mp3 {
            audio.converted.push(name.to_string());
            audio.files.push((mp3_name(name), mp3));
        } else if let Ok(wav) = folder.read(name) {
            audio.files.push((name.to_string(), wav));
        } else {
            audio.missing += 1;
        }
    }
    audio
}

/// 音声を、CPU のコアの数だけ同時に MP3 にする。names の順に返す。
fn all_mp3(folder: &AudioFolder, names: &[&String]) -> Vec<Option<Vec<u8>>> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(MOST_THREADS);
    let share = names.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let convert = |names: &[&String]| names.iter().map(|name| folder.mp3(name)).collect::<Vec<_>>();
        let running: Vec<_> = names.chunks(share).map(|names| (names.len(), scope.spawn(move || convert(names)))).collect();
        // 変換の途中で止まった分は、WAV のまま入れる
        running.into_iter().flat_map(|(count, thread)| thread.join().unwrap_or_else(|_| vec![None; count])).collect()
    })
}

//! 図の読み上げの音声のフォルダー（`.sdh/explain/audio/`）。作った音声を残し、次からは作り直さない。

use std::io;
use std::path::{Path, PathBuf};

use super::demo_files::file_inside;
use super::voice;
use crate::foundation::infrastructure::files::{join, replace, write_if_missing};
use crate::showcase::domain::speech::Speech;
use crate::showcase::domain::voice_engine::EngineUrl;
use crate::specification::domain::record_place::EXPLAIN_DIR;

/// 音声を git から除外する設定。読みの辞書は、git に入れる。
const IGNORE_CONTENT: &str = "# sdh が置く。読みの表（readings.yaml）はコミットし、ローカルで作る音声は除外する\naudio/\n";

#[derive(Debug, Clone)]
pub struct AudioFolder {
    /// `.gitignore` と、読みの辞書も置くフォルダー
    folder: PathBuf,
}

impl AudioFolder {
    pub fn of(root: &Path) -> AudioFolder {
        AudioFolder { folder: join(root, EXPLAIN_DIR) }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join("audio").join(name)
    }

    pub fn has(&self, name: &str) -> bool {
        self.path(name).is_file()
    }

    /// 作ってある音声。シンボリックリンクで外のファイルを指すものは返さない。
    pub fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        let path = self.path(name);
        if path.exists() && file_inside(&self.folder.join("audio"), name).is_none() {
            return Err(io::Error::other("音声のフォルダーの外を指しています"));
        }
        std::fs::read(path)
    }

    /// 音声を作る前に、git から除外する設定を置く。すでにあれば、書き換えない。
    pub fn exclude_from_git(&self) {
        // 置けなくても音声は作れるので、続ける
        let _ = write_if_missing(&self.folder.join(".gitignore"), IGNORE_CONTENT);
    }

    /// 音声（WAV）を作って残す。
    pub fn make(&self, url: &EngineUrl, name: &str, speech: &Speech) -> Result<(), String> {
        let wav = voice::synthesize(url, speech).map_err(|reason| format!("{reason}（audio/{name}）"))?;
        let path = self.path(name);
        // 同じ案件で sdh が 2 つ動いていても、書きかけが混ざらないように、プロセスごとに名前を分ける
        replace(&path, &format!("part{}", std::process::id()), wav).map_err(|reason| format!("{} に書けません：{reason}", path.display()))
    }

    /// 音声を MP3 にしたもの。作った MP3 は隣に残す。変換できなければ None。
    pub fn mp3(&self, name: &str) -> Option<Vec<u8>> {
        let mp3_name = mp3_name(name);
        if let Ok(mp3) = self.read(&mp3_name) {
            return Some(mp3);
        }
        let mp3 = voice::wav_to_mp3(&self.read(name).ok()?).ok()?;
        // 残せなくても、zip には入れられる
        let _ = replace(&self.path(&mp3_name), "mp3.part", &mp3);
        Some(mp3)
    }
}

/// 音声を MP3 にしたときのファイル名。
pub fn mp3_name(name: &str) -> String {
    name.replace(".wav", ".mp3")
}

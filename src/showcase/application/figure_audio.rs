//! サーバーが返す、図の読み上げの音声。求められたときに 1 つずつ作り、起動した VOICEVOX は、使い終わったら停止する。

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::audio_folder::AudioFolder;
use super::voice;
use crate::showcase::domain::page_url::is_audio_name;
use crate::showcase::domain::speech::Speech;
use crate::showcase::domain::voice_engine::{CONTAINER, EngineRequest, EngineUrl, StartedEngine, VoiceEnvironment};

/// 接続に失敗した後、接続し直さない時間。図を開くたびに待たせない。
const RETRY_AFTER: Duration = Duration::from_secs(30);
/// 音声を作らないままこの時間が過ぎたら、起動した VOICEVOX を停止する。
pub const IDLE_LIMIT: Duration = Duration::from_secs(60);
/// 停止するかを調べる間隔。
const IDLE_CHECK: Duration = Duration::from_secs(5);

/// 音声を返せない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioError {
    /// 資料に無い音声
    Unknown(String),
    /// 今は作れない
    Unavailable(String),
}

/// 図の読み上げの音声。
pub struct FigureAudio {
    folder: AudioFolder,
    request: EngineRequest,
    environment: VoiceEnvironment,
    /// 返したページにある音声。ここに無い文は、音声にしない
    known: Mutex<BTreeMap<String, Speech>>,
    /// 音声を作るときと、VOICEVOX を停止するときに、ロックする
    engine: Mutex<EngineUse>,
    /// 端末に出す行
    log: Sender<String>,
}

/// VOICEVOX の使用の状況。
struct EngineUse {
    /// 接続できた場所か、接続できなかった時刻と理由
    connected: Option<Result<EngineUrl, (Instant, String)>>,
    /// sdh が起動したもの。人が起動したものなら None で、停止しない（方針 StopOwnEngine）
    started: Option<StartedEngine>,
    last_used: Instant,
}

/// ロックを取る。ほかのスレッドが途中で止まっていても、続ける。
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FigureAudio {
    pub fn new(root: &Path, request: EngineRequest, environment: VoiceEnvironment, log: Sender<String>) -> FigureAudio {
        FigureAudio {
            folder: AudioFolder::of(root),
            request,
            environment,
            known: Mutex::default(),
            engine: Mutex::new(EngineUse { connected: None, started: None, last_used: Instant::now() }),
            log,
        }
    }

    /// 端末に 1 行出す。
    pub fn say(&self, line: String) {
        // 端末に書く側が終わっていれば、出す所が無い
        let _ = self.log.send(line);
    }

    /// 返したページにある音声を覚える。
    pub fn remember(&self, voices: impl IntoIterator<Item = (String, Speech)>) {
        lock(&self.known).extend(voices);
    }

    /// 音声（WAV）。まだ無ければ作る。
    pub fn wav(&self, name: &str) -> Result<Vec<u8>, AudioError> {
        if !is_audio_name(name) {
            return Err(AudioError::Unknown("ありません".into()));
        }
        if let Ok(wav) = self.folder.read(name) {
            return Ok(wav);
        }
        let speech = lock(&self.known).get(name).cloned();
        let speech = speech.ok_or_else(|| AudioError::Unknown("このページにない音声です（ページを読み込み直してください）".into()))?;
        let mut engine = lock(&self.engine);
        // ロックを待つ間に、同じ音声ができていることがある
        if !self.folder.has(name) {
            self.make(&mut engine, name, &speech).map_err(AudioError::Unavailable)?;
        }
        self.folder.read(name).map_err(|reason| AudioError::Unavailable(reason.to_string()))
    }

    fn make(&self, engine: &mut EngineUse, name: &str, speech: &Speech) -> Result<(), String> {
        let url = self.connect(engine)?;
        self.folder.exclude_from_git();
        let made = self.folder.make(&url, name, speech);
        engine.last_used = Instant::now();
        made
    }

    /// VOICEVOX に接続する。無ければ起動する。
    fn connect(&self, engine: &mut EngineUse) -> Result<EngineUrl, String> {
        match &engine.connected {
            Some(Ok(url)) => return Ok(url.clone()),
            Some(Err((at, reason))) if at.elapsed() < RETRY_AFTER => return Err(reason.clone()),
            _ => {}
        }
        match voice::connect(&self.request, &self.environment, &mut LineLog::new(&self.log)) {
            Ok(ready) => {
                self.say(format!("VOICEVOX {}（{}）", ready.version, ready.url));
                engine.started = ready.started.or(engine.started.take());
                engine.connected = Some(Ok(ready.url.clone()));
                Ok(ready.url)
            }
            Err(reason) => {
                self.say(format!("エラー：{reason}"));
                engine.connected = Some(Err((Instant::now(), reason.clone())));
                Err(reason)
            }
        }
    }

    /// 使い終わった VOICEVOX を停止し続ける。戻らない。
    pub fn keep_stopping_idle(&self) -> ! {
        loop {
            std::thread::sleep(IDLE_CHECK);
            self.stop_if_idle(IDLE_LIMIT);
        }
    }

    /// limit の間、音声を作っていなければ、sdh が起動した VOICEVOX を停止する。
    pub fn stop_if_idle(&self, limit: Duration) {
        let mut engine = lock(&self.engine);
        if engine.last_used.elapsed() < limit {
            return;
        }
        let Some(started) = engine.started.take() else { return };
        engine.connected = None;
        self.say(if voice::stop(&started, &self.environment) {
            "音声を作り終えたので、起動した VOICEVOX を停止しました（要るときは、また起動します）".into()
        } else {
            format!("起動した VOICEVOX を停止できませんでした（{started} stop {CONTAINER}）")
        });
    }
}

/// 書かれた文字を、1 行ずつ端末へ送る。時間のかかる起動の途中の状況を、その場で見せる。
struct LineLog<'a> {
    log: &'a Sender<String>,
    rest: Vec<u8>,
}

impl<'a> LineLog<'a> {
    fn new(log: &'a Sender<String>) -> LineLog<'a> {
        LineLog { log, rest: vec![] }
    }

    fn send(&self, line: &[u8]) {
        let _ = self.log.send(String::from_utf8_lossy(line).into_owned());
    }
}

impl Write for LineLog<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.rest.extend_from_slice(bytes);
        while let Some(end) = self.rest.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.rest.drain(..=end).collect();
            self.send(&line[..end]);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if !self.rest.is_empty() {
            let rest = std::mem::take(&mut self.rest);
            self.send(&rest);
        }
        Ok(())
    }
}

impl Drop for LineLog<'_> {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_is_sent_at_once() {
        let (log, lines) = std::sync::mpsc::channel();
        let mut writer = LineLog::new(&log);
        write!(writer, "一行目\n二行").unwrap();
        assert_eq!(lines.try_iter().collect::<Vec<_>>(), ["一行目"]);
        drop(writer);
        assert_eq!(lines.try_iter().collect::<Vec<_>>(), ["二行"]);
    }
}

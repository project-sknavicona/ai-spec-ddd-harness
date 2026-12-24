//! コンテナの実行環境（podman・docker など）で、VOICEVOX のコンテナを起動・停止する。
//! コマンドは時間を区切って実行し、応答しない実行環境を待ち続けない。

use std::io::{Write, sink};
use std::time::Duration;

use super::progress::{self, WaitError, command};
use crate::showcase::domain::voice_engine::{CONTAINER, IMAGE, RUNTIMES, VoiceEnvironment, port_mapping};

const INFO_LIMIT: Duration = Duration::from_secs(30);
/// 削除・確認・停止の時間の上限。
const SHORT_LIMIT: Duration = Duration::from_secs(60);
const RUN_LIMIT: Duration = Duration::from_secs(120);
const PULL_LIMIT: Duration = Duration::from_secs(20 * 60);

/// 使う実行環境。given（`--runtime` の値）があれば、それだけ。空なら、`info` が成功したものをすべて、試す順に返す。
pub fn usable_runtimes(given: &str, environment: &VoiceEnvironment) -> Vec<String> {
    if !given.is_empty() {
        return vec![given.to_string()];
    }
    let is_usable = |name: &&str| Runtime::new(name, environment).succeeds(&["info"], INFO_LIMIT);
    RUNTIMES.into_iter().filter(is_usable).map(str::to_string).collect()
}

/// 実行環境 1 つ。
pub struct Runtime<'a> {
    name: &'a str,
    environment: &'a VoiceEnvironment,
}

impl<'a> Runtime<'a> {
    pub fn new(name: &'a str, environment: &'a VoiceEnvironment) -> Runtime<'a> {
        Runtime { name, environment }
    }

    /// VOICEVOX のコンテナを起動する。応答は待たない。失敗したら、作りかけのコンテナを残さない。
    pub fn start(&self, port: u16, log: &mut dyn Write) -> Result<(), String> {
        let name = self.name;
        let _ = writeln!(log, "{name} で起動します");
        // 前に残ったコンテナは、名前が重なり、ポートの割り当ても違うことがあるので、使わずに消す
        let _ = self.run(&["rm", "-f", CONTAINER], SHORT_LIMIT, log);
        if !self.run(&["image", "inspect", IMAGE], SHORT_LIMIT, log).is_ok_and(|done| done.success) {
            let _ = writeln!(log, "イメージを取得します（初回だけ。数分かかります）");
            let pulled = self.run(&["pull", IMAGE], PULL_LIMIT, log)?;
            if !pulled.success {
                return Err(format!("VOICEVOX のイメージを取得できません（{name} pull {IMAGE} が失敗）：{}", pulled.stderr));
            }
        }
        let mapping = port_mapping(port, self.environment.in_container);
        let started = self.run(&["run", "-d", "--rm", "--name", CONTAINER, "-p", &mapping, IMAGE], RUN_LIMIT, log);
        let reason = match started {
            Ok(done) if done.success => return Ok(()),
            Ok(done) => format!("{name} run が失敗。ポート {port} がほかで使われていないか確かめてください：{}", done.stderr),
            Err(e) => e,
        };
        self.remove();
        Err(reason)
    }

    /// 停止する。停止したら真。
    pub fn stop(&self) -> bool {
        self.succeeds(&["stop", CONTAINER], SHORT_LIMIT)
    }

    /// 動いていても消す。
    pub fn remove(&self) {
        self.succeeds(&["rm", "-f", CONTAINER], SHORT_LIMIT);
    }

    fn succeeds(&self, args: &[&str], limit: Duration) -> bool {
        self.run(args, limit, &mut sink()).is_ok_and(|done| done.success)
    }

    fn run(&self, args: &[&str], limit: Duration, log: &mut dyn Write) -> Result<progress::Finished, String> {
        let name = self.name;
        let shown = format!("{name} {}", args.join(" "));
        let mut report = |elapsed: Duration| {
            let _ = writeln!(log, "{shown} を待っています（{} 秒）", elapsed.as_secs());
        };
        let mut command = command(name, self.environment.command_path.as_ref());
        progress::run(command.args(args), Some(limit), &mut report).map_err(|e| match e {
            WaitError::NotStarted(e) => format!("{name} を実行できません：{e}"),
            WaitError::Unknown(e) => format!("{shown} を待てません：{e}"),
            WaitError::TimedOut => format!("{shown} が {} 秒たっても終わらないので、止めました", limit.as_secs()),
        })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_does_not_return_is_stopped() {
        let environment = VoiceEnvironment::default();
        let e = Runtime::new("sleep", &environment).run(&["30"], Duration::from_secs(1), &mut sink()).err().unwrap();
        assert_eq!(e, "sleep 30 が 1 秒たっても終わらないので、止めました");
    }

    #[test]
    fn result_and_stderr() {
        let environment = VoiceEnvironment::default();
        let done = Runtime::new("sh", &environment).run(&["-c", "echo oops >&2; exit 3"], SHORT_LIMIT, &mut sink()).unwrap();
        assert_eq!((done.success, done.stderr.as_str()), (false, "oops"));
        assert!(Runtime::new("sdh-no-such-command", &environment).run(&[], SHORT_LIMIT, &mut sink()).err().unwrap().contains("実行できません"));
    }
}

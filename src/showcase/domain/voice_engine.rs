//! VOICEVOX ENGINE の場所と、起動・停止の決まり。
//!
//! 方針 StopOwnEngine（POL-0802-OWN-ENGINE）：停止するのは、sdh が起動したものだけにする。そのため、起動したときは
//! 必ず [`StartedEngine`] を返し、停止には [`StartedEngine`] を渡す。人が起動したものには、停止する手段を作らない。

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

/// 使う VOICEVOX ENGINE のバージョン。コンテナと、この PC に入れるもので同じにする。
pub const ENGINE_VERSION: &str = "0.26.1";
/// 起動するコンテナのイメージ。
pub const IMAGE: &str = "voicevox/voicevox_engine:cpu-0.26.1";
/// 起動するコンテナの名前。
pub const CONTAINER: &str = "sdh-voicevox";
/// コンテナの中で VOICEVOX ENGINE が使うポート。
const CONTAINER_PORT: u16 = 50021;
/// URL の指定が無いときに、最初に試す場所。
const DEFAULT_URL: &str = "http://127.0.0.1:50021";
/// コンテナの中から、コンテナを動かしている PC を指す名前。
const HOST_ALIASES: [&str; 2] = ["host.containers.internal", "host.docker.internal"];
/// コンテナの実行環境のコマンド。試す順。docker が podman につながっているとポートの割り当てで応答しなくなることがあるので、
/// podman を先に試す。podman-remote は、開発コンテナの中から外の podman を使うもの。
pub const RUNTIMES: [&str; 4] = ["podman", "podman-remote", "docker", "nerdctl"];
/// この PC に入れた VOICEVOX ENGINE を、実行環境の名前の代わりに指す語。
const LOCAL: &str = "local";

/// VOICEVOX ENGINE の URL。`http://` だけを使える。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineUrl {
    pub host: String,
    pub port: u16,
    /// ポートの後ろのパス。末尾の `/` は含まない
    pub base: String,
}

impl EngineUrl {
    /// `http://ホスト[:ポート][/パス]` を読む。ポートを省くと 80。IPv6 は `[::1]` と書く。
    pub fn parse(url: &str) -> Result<EngineUrl, String> {
        let rest = url.strip_prefix("http://").ok_or_else(|| format!("URL は http:// で始めてください：{url}"))?;
        let (address, base) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        // IPv6 の中の : を、ポートの区切りと間違えない
        let host_end = address.rfind(']').unwrap_or(0);
        let (host, port) = match address[host_end..].rfind(':') {
            Some(at) => {
                let (host, port) = address.split_at(host_end + at);
                (host, port[1..].parse().map_err(|_| format!("ポートが読めません：{url}"))?)
            }
            None => (address, 80),
        };
        let host = host.trim_start_matches('[').trim_end_matches(']');
        if host.is_empty() {
            return Err(format!("ホストがありません：{url}"));
        }
        Ok(EngineUrl { host: host.into(), port, base: base.trim_end_matches('/').into() })
    }

    /// この PC を指すか。sdh が VOICEVOX を起動してよいのは、このときだけ。
    pub fn is_this_pc(&self) -> bool {
        matches!(self.host.as_str(), "127.0.0.1" | "localhost" | "::1")
    }

    /// URL に書くホスト。IPv6 は角括弧で囲む。
    pub fn bracketed_host(&self) -> String {
        if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() }
    }
}

impl fmt::Display for EngineUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "http://{}:{}{}", self.bracketed_host(), self.port, self.base)
    }
}

/// VOICEVOX を探す場所と、無いときの起動の仕方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineRequest {
    pub url: EngineUrl,
    /// URL の指定が無いか。無ければ、コンテナの外の PC で動いているものも探す
    pub is_default_url: bool,
    /// 使う実行環境。空なら、使えるものを順に試し、どれも使えなければ、この PC に入れて起動する
    pub runtime: String,
    /// 起動してから応答を待つ時間
    pub wait: Duration,
}

impl EngineRequest {
    /// url と runtime は、指定が無ければ空。
    pub fn new(url: &str, runtime: &str, wait: Duration) -> Result<EngineRequest, String> {
        let is_default_url = url.is_empty();
        let url = EngineUrl::parse(if is_default_url { DEFAULT_URL } else { url })?;
        Ok(EngineRequest { url, is_default_url, runtime: runtime.into(), wait })
    }

    /// 接続を試す URL。試す順。has_address は、名前を引けるかを調べる関数。
    pub fn candidates(&self, has_address: &dyn Fn(&str, u16) -> bool) -> Vec<EngineUrl> {
        let mut out = vec![self.url.clone()];
        if self.is_default_url && self.url.is_this_pc() {
            let aliases = HOST_ALIASES.into_iter().filter(|host| has_address(host, self.url.port));
            out.extend(aliases.map(|host| EngineUrl { host: host.into(), ..self.url.clone() }));
        }
        out
    }
}

/// sdh が起動した VOICEVOX。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartedEngine {
    /// コンテナ。値は、起動に使った実行環境のコマンド
    Container(String),
    /// この PC に入れた VOICEVOX ENGINE
    Local,
}

impl StartedEngine {
    /// `--runtime` の値から、sdh が前に起動したものを指す。
    pub fn of_runtime(runtime: &str) -> StartedEngine {
        if runtime == LOCAL { StartedEngine::Local } else { StartedEngine::Container(runtime.into()) }
    }
}

/// 実行環境のコマンドの名前か `local`。
impl fmt::Display for StartedEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            StartedEngine::Container(runtime) => runtime,
            StartedEngine::Local => LOCAL,
        })
    }
}

/// 接続できた VOICEVOX。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyEngine {
    pub version: String,
    pub url: EngineUrl,
    /// sdh が起動したもの。使い終わったら停止する。人が起動したものなら None で、停止しない
    pub started: Option<StartedEngine>,
}

/// VOICEVOX の処理が使う、環境の値。テストでは、値を決めて渡す。
#[derive(Debug, Clone, Default)]
pub struct VoiceEnvironment {
    /// 環境変数 VOICEVOX_URL。無ければ空
    pub url: String,
    /// コマンドを探す PATH。None なら、sdh の PATH を使う
    pub command_path: Option<OsString>,
    /// 利用者のデータのフォルダー。分からなければ None
    pub data_dir: Option<PathBuf>,
    /// sdh がコンテナの中で動いているか
    pub in_container: bool,
}

/// コンテナのポートの割り当て（`-p` の値）。
/// コンテナの中の sdh からは、127.0.0.1 に割り当てたポートに接続できないので、そのときだけ、すべてのアドレスに割り当てる。
pub fn port_mapping(port: u16, in_container: bool) -> String {
    let address = if in_container { "" } else { "127.0.0.1:" };
    format!("{address}{port}:{CONTAINER_PORT}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_forms() {
        let shown = |url: &str| EngineUrl::parse(url).map(|u| u.to_string());
        assert_eq!(shown("http://[::1]:8080/v//"), Ok("http://[::1]:8080/v".into()));
        assert_eq!(shown("http://localhost"), Ok("http://localhost:80".into()));
        assert_eq!(shown("http://[::1]"), Ok("http://[::1]:80".into()));
        assert!(shown("http://:1").unwrap_err().starts_with("ホストがありません"));
        assert!(shown("http://a:x").unwrap_err().starts_with("ポートが読めません"));
        assert!(EngineUrl::parse("http://[::1]").unwrap().is_this_pc());
    }

    #[test]
    fn aliases_only_without_url() {
        let hosts = |url: &str| {
            let request = EngineRequest::new(url, "", Duration::ZERO).unwrap();
            request.candidates(&|host, _| host == "host.docker.internal").into_iter().map(|u| u.to_string()).collect::<Vec<_>>()
        };
        assert_eq!(hosts(""), ["http://127.0.0.1:50021", "http://host.docker.internal:50021"]);
        assert_eq!(hosts("http://127.0.0.1:50021"), ["http://127.0.0.1:50021"]);
    }

    #[test]
    fn port_is_open_to_all_only_in_a_container() {
        assert_eq!((port_mapping(1, false).as_str(), port_mapping(1, true).as_str()), ("127.0.0.1:1:50021", "1:50021"));
    }
}

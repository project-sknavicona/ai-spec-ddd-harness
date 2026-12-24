//! ビルドした sdh explain を動かす。サーバーは、値が使われなくなると止まる。
//!
//! 利用者の VOICEVOX・コンテナ・ブラウザーに触れないよう、PATH には git だけを置き、VOICEVOX の URL を必ず渡す。

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use super::tools::FakeTools;
use crate::support::confirming::{Confirming, change, full_project};
use crate::support::spec_project::SpecProject;
use crate::support::{Output, Workspace};

/// この PC の外の、名前を引けない VOICEVOX。接続に失敗し、起動もしない。
pub const NO_VOICEVOX: &str = "http://voicevox.invalid:9";

/// git のほかには、何のコマンドも無い環境。
pub fn only_git() -> FakeTools {
    FakeTools::none().with("git", "exec git \"$@\"")
}

/// 実行したコマンドのうち、git のほかのもの。
pub fn calls(tools: &FakeTools) -> Vec<String> {
    tools.calls().into_iter().filter(|call| !call.starts_with("git ")).collect()
}

fn command(w: &Workspace, tools: &FakeTools, args: &[&str]) -> Command {
    let environment = tools.environment();
    let data = environment.data_dir.unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_sdh"));
    command.arg("explain").args(args).current_dir(w.path()).stdin(Stdio::null());
    command.env("PATH", environment.command_path.unwrap()).env("XDG_DATA_HOME", &data).env("HOME", &data).env_remove("VOICEVOX_URL");
    command
}

/// 終わるまで待つ使い方（--export・--kana・--stop と、起動できない場合）で sdh explain を実行する。
pub fn explain_with(w: &Workspace, tools: &FakeTools, args: &[&str]) -> Output {
    let done = command(w, tools, args).output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    let out = Output { code: done.status.code().unwrap(), stdout: text(done.stdout), stderr: text(done.stderr) };
    println!("実際: sdh explain {args:?} の終了コード={}\n実際: 標準出力={}\n実際: 標準エラー={}", out.code, out.stdout, out.stderr);
    out
}

pub fn explain(w: &Workspace, args: &[&str]) -> Output {
    explain_with(w, &only_git(), args)
}

/// 動いている sdh explain。
pub struct Server {
    child: Child,
    pub port: u16,
    /// 起動したときに標準出力に出た行
    pub shown: String,
    /// 動いている間に使うコマンド
    pub tools: FakeTools,
    log: Workspace,
}

/// サーバーの応答。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    /// 1 行目と見出し
    pub head: String,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

impl Server {
    /// 空いているポートで起動し、待ち受けるまで待つ。
    pub fn start(w: &Workspace) -> Server {
        Server::start_with(w, only_git(), &["--no-open", "--url", NO_VOICEVOX])
    }

    /// 空いているポートで、引数を足して起動する。
    pub fn start_with(w: &Workspace, tools: FakeTools, args: &[&str]) -> Server {
        Server::start_exactly(w, tools, &[args, &["--port", &free_port().to_string()]].concat())
    }

    /// 引数をそのまま渡して起動する。
    pub fn start_exactly(w: &Workspace, tools: FakeTools, args: &[&str]) -> Server {
        let log = Workspace::empty();
        let stderr = std::fs::File::create(log.join("stderr")).unwrap();
        let mut child = command(w, &tools, args).stdout(Stdio::piped()).stderr(stderr).spawn().unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let shown: Vec<String> = lines.by_ref().take(2).map(Result::unwrap).collect();
        println!("実際: 標準出力={shown:#?}");
        let port = shown.first().and_then(|line| line.strip_prefix("http://127.0.0.1:")?.split('/').next()?.parse().ok());
        let mut server = Server { child, port: 0, shown: shown.join("\n"), tools, log };
        server.port = port.unwrap_or_else(|| panic!("起動していません: {}", server.stderr()));
        server
    }

    /// 端末（標準エラー）に出た文。
    pub fn stderr(&self) -> String {
        let text = self.log.read("stderr");
        println!("実際: 標準エラー={text}");
        text
    }

    pub fn is_running(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    pub fn request(&self, method: &str, target: &str) -> Reply {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
        write!(stream, "{method} {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        let mut answer = vec![];
        stream.read_to_end(&mut answer).unwrap();
        let end = answer.windows(4).position(|end| end == b"\r\n\r\n").unwrap();
        let head = String::from_utf8(answer[..end].to_vec()).unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        println!("実際: {method} {target} → {status}（{} バイト）", answer.len() - end - 4);
        Reply { status, head, body: answer[end + 4..].to_vec() }
    }

    pub fn get(&self, target: &str) -> Reply {
        self.request("GET", target)
    }

    /// 200 で返るページ。
    pub fn page(&self, target: &str) -> String {
        let reply = self.get(target);
        assert_eq!(reply.status, 200, "{target}");
        reply.text()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    TcpListener::bind("0.0.0.0:0").unwrap().local_addr().unwrap().port()
}

/// 続けて 10 個のポートを使用中にする。先頭の番号と、使用中にしている間だけ持つ値。
pub fn ten_used_ports() -> (u16, Vec<TcpListener>) {
    for _ in 0..200 {
        let first = free_port();
        let used: Vec<TcpListener> = (first..first.saturating_add(10)).map_while(|port| TcpListener::bind(("0.0.0.0", port)).ok()).collect();
        if used.len() == 10 {
            return (first, used);
        }
    }
    panic!("続けて 10 個空いているポートがありません");
}

pub const DECISION: &str = "---\nformat: sdh/decision@1\nid: ADR-0001\ntitle: 一覧は毎朝作る\nrelates_to: [main]\nrejected:\n  - { option: 夜に作る, reason: 朝の返却が入らない }\n---\n# 決めたこと\n";
/// STORY-0001 に応える機能 FEAT-0001。
pub const FEATURE: &str = "format: sdh/feature@1\nid: FEAT-0001\ntitle: 朝の一覧\nstories: [STORY-0001]\nrequirements:\n  - { id: REQ-0001-01-LIST, ears: 督促の対象を出す, rationale: 漏れを防ぐため, touches: { elements: [Loan] } }\nacceptance:\n  - { id: AC@0001-01-LIST, requirement: REQ-0001-01-LIST, given: 期限切れが 1 件, when: 開く, then: 1 件出る }\n";

/// すべての工程と、ストーリー・変更要求・設計判断の記録がある案件。
pub fn whole_project() -> SpecProject {
    full_project()
        .with("spec/features/FEAT-0001.yaml", FEATURE)
        .with("spec/changes/CHG-0001.yaml", &change("CHG-0001", "REQ-0001-01-LIST", "story: STORY-0001\n"))
        .with("spec/decisions/ADR-0001.md", DECISION)
        .with("spec/strategic/glossary.yaml", "format: sdh/glossary@1\nterms:\n  - { term: 督促, definition: 返却をお願いする連絡, contexts: [main] }\n")
}

/// [`whole_project`] を、git のリポジトリに置いたもの。
pub fn whole() -> Confirming {
    Confirming::new(&whole_project())
}

/// ページの図の、読み上げの音声の URL。出る順で、重なりは除く。
pub fn audio_urls(html: &str) -> Vec<String> {
    let mut urls: Vec<String> = vec![];
    for found in regex::Regex::new(r"/audio/[0-9a-f]{16}\.wav").unwrap().find_iter(html) {
        if !urls.iter().any(|url| url == found.as_str()) {
            urls.push(found.as_str().to_string());
        }
    }
    urls
}

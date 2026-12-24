//! bin/sdh・scripts/・ワークフローの run を、ほかのコマンドをまねるスクリプトと一緒に実行する。
//! 利用者のフォルダーを書き換えないよう、HOME と XDG_DATA_HOME はいつも一時フォルダーに向ける。
//! ネットワークには接続しない。curl・wget・gh は、まねるスクリプトだけを使う。

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;

use sdh::foundation::domain::yaml_node::Node;

use super::{Output, Workspace, repo_file};

/// bash の場所。Windows では、WSL を起動する System32 の bash.exe を避け、Git のものを使う。
static BASH: LazyLock<PathBuf> = LazyLock::new(|| {
    if !cfg!(windows) {
        return "bash".into();
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let candidates = std::env::split_paths(&path).map(|d| d.join("bash.exe"));
    candidates.into_iter().find(|p| p.is_file() && !p.to_string_lossy().to_lowercase().contains("system32")).expect("Git の bash がありません")
});

/// スクリプトを実行する一時フォルダー。files がスクリプトの対象、tools がまねるコマンドの場所になる。
pub struct ScriptRun {
    pub files: Workspace,
    home: Workspace,
    tools: Workspace,
    envs: Vec<(String, String)>,
    /// PATH を tools だけにするか。
    isolated: bool,
}

impl ScriptRun {
    pub fn new() -> ScriptRun {
        let s = ScriptRun { files: Workspace::empty(), home: Workspace::empty(), tools: Workspace::empty(), envs: vec![], isolated: false };
        if cfg!(target_os = "macos") {
            // macOS に無いコマンドと、書き方の違うコマンドを、Linux と同じ形で使えるようにする
            s.tool("sha256sum", "exec shasum -a 256 \"$@\"");
            s.tool("stat", "exec /usr/bin/stat -f %m \"$3\"");
        }
        s
    }

    /// 端末で使う sdh を置くフォルダーの親（XDG_DATA_HOME）。
    pub fn data_home(&self) -> PathBuf {
        self.home.join("data")
    }

    /// コマンドをまねるスクリプトを置く。body は bash で書く。
    pub fn tool(&self, name: &str, body: &str) {
        executable(&self.tools, name, &bash_script(body));
    }

    /// まねるコマンドを消す。
    pub fn remove_tool(&self, name: &str) {
        self.tools.remove(name);
    }

    /// 実行できるスクリプトを、files の中に置く。
    pub fn program(&self, rel: &str, body: &str) {
        executable(&self.files, rel, &bash_script(body));
    }

    /// このリポジトリのスクリプトを、files の同じ場所にコピーする。
    pub fn copy_script(&self, rel: &str) {
        executable(&self.files, rel, &repo_file(rel));
    }

    /// uname の結果を決める。
    pub fn uname(&self, system: &str, machine: &str) {
        self.tool("uname", &format!("case \"$1\" in -s) echo '{system}' ;; -m) echo '{machine}' ;; esac"));
    }

    /// PATH を、まねるコマンドと、names の本物のコマンドだけにする。
    pub fn only_tools(&mut self, names: &[&str]) {
        for name in names {
            self.tool(name, &format!("exec '{}' \"$@\"", real_command(name)));
        }
        self.isolated = true;
    }

    pub fn env(&mut self, name: &str, value: impl Into<String>) {
        self.envs.retain(|(n, _)| n != name);
        self.envs.push((name.into(), value.into()));
    }

    /// files の中のスクリプトを、引数を付けて実行する。
    pub fn run(&self, script: &str, args: &[&str]) -> Output {
        finish(self.command(&self.files.join(script), args))
    }

    /// ワークフローの run の内容を、GitHub Actions の `shell: bash` を書かないときと同じ `bash -e` で、files を作業フォルダーにして実行する。
    pub fn step(&self, run: &str) -> Output {
        self.home.write("step.sh", run);
        let mut c = self.bash();
        c.arg("-e").arg(self.home.join("step.sh"));
        finish(c)
    }

    pub fn command(&self, script: &Path, args: &[&str]) -> Command {
        let mut c = self.bash();
        c.arg(script).args(args);
        c
    }

    fn bash(&self) -> Command {
        let mut c = Command::new(&*BASH);
        for (name, _) in std::env::vars_os() {
            if ["SDH_", "GITHUB_", "GIT_", "XDG_"].iter().any(|p| name.to_string_lossy().starts_with(p)) {
                c.env_remove(&name);
            }
        }
        let mut path = vec![self.tools.path().to_path_buf()];
        if !self.isolated {
            path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
        }
        c.env("PATH", std::env::join_paths(path).unwrap()).env("HOME", self.home.path()).env("XDG_DATA_HOME", self.data_home());
        c.env("GIT_CONFIG_GLOBAL", self.home.join("no-gitconfig")).env("GIT_CONFIG_NOSYSTEM", "1");
        c.envs(self.envs.iter().map(|(n, v)| (n, v))).current_dir(self.files.path()).stdin(Stdio::null());
        c
    }
}

/// 実行できるファイルを書く。
fn executable(place: &Workspace, rel: &str, content: &str) {
    place.write(rel, content);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(place.join(rel), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// まねるコマンドの内容。
fn bash_script(body: &str) -> String {
    format!("#!{}\n{body}\n", real_command("bash"))
}

/// コマンドの本当の場所（bash で使える形）。
fn real_command(name: &str) -> String {
    let out = Command::new(&*BASH).args(["-c", "type -P \"$0\"", name]).output().expect("bash を実行できません");
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert!(!path.is_empty(), "{name} がありません");
    path
}

pub fn finish(mut c: Command) -> Output {
    let out = c.output().unwrap_or_else(|e| panic!("{c:?} を実行できません: {e}"));
    output(out)
}

pub fn output(out: std::process::Output) -> Output {
    Output {
        code: out.status.code().expect("シグナルで終了しました"),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// ワークフローのジョブ。
pub fn job<'a>(workflow: &'a Node, name: &str) -> &'a Node {
    workflow.get("jobs").and_then(|j| j.get(name)).unwrap_or_else(|| panic!("ジョブ {name} がありません"))
}

/// ジョブの手順のうち、run に text を含むもの 1 つの run の内容。
pub fn step_with(job: &Node, text: &str) -> String {
    let runs = job.get("steps").into_iter().flat_map(|s| &s.content).filter_map(|s| s.get("run"));
    let found: Vec<&Node> = runs.filter(|r| r.value.contains(text)).collect();
    assert_eq!(found.len(), 1, "run に「{text}」を含む手順が 1 つではありません");
    found[0].value.clone()
}

//! 受入テストで共通に使う処理。
//!
//! | したいこと | 使うもの |
//! |---|---|
//! | 空の案件・適合テストの入力を写した案件を用意する | [`Workspace::empty`]・[`Workspace::from_case`] |
//! | ファイルを書く・読む・消す・一覧にする | [`Workspace::write`]・[`Workspace::read`]・[`Workspace::remove`]・[`Workspace::files`] |
//! | git のリポジトリにする・コミットする・git を実行する | [`Workspace::init_git`]・[`Workspace::commit_all`]・[`Workspace::git`] |
//! | 実行ファイルを動かし、終了コードと出力を調べる | [`Workspace::sdh`]・[`run_sdh`]・[`Output`] |
//! | 人の端末かの確認と標準入力を差し替えて、入口の関数からコマンドを動かす | [`enter`] |
//! | 引数の一覧を作る | [`strings`] |
//! | このリポジトリのファイルを読む | [`repo_root`]・[`repo_file`] |
//! | Rust のソースの参照を調べる | [`rust_source`] |
//! | 仕様だけの例の案件を用意し、形の誤りを調べる | [`spec_project::SpecProject`] |
//! | 例の案件を判定し、指摘を調べる | [`judging::judged_project`]・[`judging::messages`]・[`judging::Want`] |
//! | コードのある例の案件を用意し、基点とも比べて判定する | [`code_project::code_project`]・[`code_project::judged_against`] |
//! | 例の案件で審査・承認のコマンドを動かし、記録と状態を調べる | [`confirming::Confirming`] |
//! | 2 つのブランチで変えた案件を、git のマージの途中にする | [`merging::diverged`]・[`merging::start_merge`] |
//! | まだ無い名前を仕様に先に書いた案件を用意する | [`planned::ordering`]・[`planned::with_coupon`] |
//! | シェルスクリプトを、コマンドをまねて実行する | [`scripts::ScriptRun`] |

// 後の機能のテストが使う処理も先に置くので、まだ使っていないものへの警告を止める
#![allow(dead_code)]

pub mod code_project;
pub mod confirming;
pub mod judging;
pub mod merging;
pub mod planned;
pub mod rust_source;
pub mod scripts;
pub mod since_baseline;
pub mod spec_project;
pub mod yaml_write_0_9_19;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use sdh::confirmation::presentation::console::Console;
use sdh::foundation::infrastructure::files;
use sdh::foundation::infrastructure::temp_dir::TempDir;

/// このリポジトリの場所。
pub fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// このリポジトリのファイルを読む（`/` 区切りの相対パス）。
pub fn repo_file(rel: &str) -> String {
    let path = files::join(repo_root(), rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// 文字列の一覧を、コマンドの引数の形にする。
pub fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|x| x.to_string()).collect()
}

/// テストで使う、一時フォルダーの案件。使い終わると消える。
pub struct Workspace(TempDir);

impl Workspace {
    /// 空のフォルダー。
    pub fn empty() -> Workspace {
        Workspace(TempDir::new("sdh-accept-").expect("一時フォルダーを作れません"))
    }

    /// 適合テストの入力（conformance/testdata/cases/<case>/input）を写した案件。git のリポジトリにはしない。
    pub fn from_case(case: &str) -> Workspace {
        let input = repo_root().join("conformance/testdata/cases").join(case).join("input");
        let w = Workspace::empty();
        let copied = files::walk(&input, &|_| false);
        assert!(!copied.is_empty(), "適合テストの入力がありません: {case}");
        for rel in copied {
            w.write(&rel, std::fs::read(files::join(&input, &rel)).unwrap());
        }
        w
    }

    /// 案件のフォルダー。
    pub fn path(&self) -> &Path {
        self.0.path()
    }

    /// 案件の中のパス。
    pub fn join(&self, rel: &str) -> PathBuf {
        files::join(self.path(), rel)
    }

    /// ファイルを書く。親のフォルダーも作る。続けて書けるように、自分を返す。
    pub fn write(&self, rel: &str, content: impl AsRef<[u8]>) -> &Workspace {
        files::write(&self.join(rel), content).unwrap_or_else(|e| panic!("{rel} を書けません: {e}"));
        self
    }

    /// ファイルを文字列で読む。
    pub fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.join(rel)).unwrap_or_else(|e| panic!("{rel} を読めません: {e}"))
    }

    /// ファイルを消す。
    pub fn remove(&self, rel: &str) {
        std::fs::remove_file(self.join(rel)).unwrap_or_else(|e| panic!("{rel} を消せません: {e}"));
    }

    /// 案件の中のファイルの一覧（.git は除く。名前の順）。
    pub fn files(&self) -> Vec<String> {
        files::walk(self.path(), &|dir| dir == ".git")
    }

    /// git のリポジトリにする。作者は email の人になる。端末の git の設定に左右されないよう、要る設定をリポジトリに書く。
    pub fn init_git(&self, email: &str) -> &Workspace {
        self.git(&["init", "-q", "-b", "main"]);
        for (key, value) in
            [("user.email", email), ("user.name", "test"), ("commit.gpgsign", "false"), ("core.autocrlf", "false"), ("core.hooksPath", "/dev/null")]
        {
            self.git(&["config", key, value]);
        }
        self
    }

    /// すべての変更をコミットし、コミットの ID を返す。変更が無くてもコミットする。
    pub fn commit_all(&self, message: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// git を実行し、標準出力（前後の空白は除く）を返す。失敗すればテストを失敗させる。
    pub fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git").arg("-C").arg(self.path()).args(args).output().expect("git を実行できません");
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// 案件のフォルダーで、ビルドした sdh を実行する。
    pub fn sdh(&self, args: &[&str]) -> Output {
        run_sdh(self.path(), args, &[])
    }
}

/// コマンドの終了コードと出力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// 入口の関数を、標準入力と、人の端末かの確認（はいと答える）を差し替えて呼ぶ。人の端末でしか使えないコマンドを、実行ファイルを起動せずに確かめる。
pub fn enter(args: &[&str], stdin: &str) -> Output {
    let (mut stdin, mut stdout, mut stderr) = (std::io::Cursor::new(stdin.as_bytes()), vec![], vec![]);
    let console = &mut Console { stdin: &mut stdin, stdout: &mut stdout, stderr: &mut stderr, check_human: &|| Ok(()) };
    let code = sdh::entry::run(&strings(args), console);
    let text = |bytes| String::from_utf8(bytes).unwrap();
    Output { code, stdout: text(stdout), stderr: text(stderr) }
}

/// ビルドした sdh を、フォルダー dir で、環境変数 envs を足して実行する。標準入力は空にする。
pub fn run_sdh(dir: &Path, args: &[&str], envs: &[(&str, &str)]) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_sdh"))
        .args(args)
        .envs(envs.iter().copied())
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .expect("sdh を実行できません");
    Output {
        code: out.status.code().expect("sdh がシグナルで終了しました"),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

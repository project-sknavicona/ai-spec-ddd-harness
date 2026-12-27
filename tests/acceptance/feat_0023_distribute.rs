//! FEAT-0023-DISTRIBUTE の受入テスト：配布と導入。
//! AC-0024-28-LIST と AC-0024-29-PATHS（対応する環境）も、配布の対象に関わるのでここに置く。
//!
//! scripts/build-dist.sh と、ワークフローとひな型の run は、Linux の実行環境でだけ使う。
//! そのため、それらを実行するテストは Linux でだけ動かす。bin/sdh のテストは、どの OS でも動かす。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, SystemTime};

use sdh::foundation::domain::digest::sha256_hex;
use sdh::foundation::domain::json::JsonValue;
use sdh::foundation::domain::json_read;
use sdh::foundation::domain::yaml_node::{self, Node};
use sdh::procedure::domain::command_line::{Invocation, invocations};
use sdh::procedure::domain::document::ProcedureDocument;
use sdh::procedure::domain::reference_check::{unknown_commands, unknown_options};

use crate::feat_0022_procedure::actual_commands;
use crate::support::scripts::{ScriptRun, finish, job, output};
#[cfg(target_os = "linux")]
use crate::support::scripts::step_with;
use crate::support::{Output, Workspace, repo_file, repo_root, since_baseline};

const TARGETS: [&str; 6] = [
    "x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl", "x86_64-pc-windows-gnu", "aarch64-pc-windows-gnullvm",
    "x86_64-apple-darwin", "aarch64-apple-darwin",
];
const LINUX: &str = "x86_64-unknown-linux-musl";

/// 配布する実行ファイルの名前。
fn binary(target: &str) -> String {
    format!("sdh-{target}{}", if target.contains("windows") { ".exe" } else { "" })
}

fn set<S: AsRef<str>>(items: impl IntoIterator<Item = S>) -> BTreeSet<String> {
    items.into_iter().map(|s| s.as_ref().to_string()).collect()
}

pub fn yaml(rel: &str) -> Node {
    yaml_node::parse(&repo_file(rel)).unwrap_or_else(|e| panic!("{rel}: {e}")).unwrap_or_else(|| panic!("{rel} が空です"))
}

fn json(rel: &str) -> JsonValue {
    json_read::parse(&repo_file(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

pub fn plugin_version() -> String {
    json(".claude-plugin/plugin.json").get("version").and_then(|v| v.as_str()).expect("version がありません").to_string()
}

// ---- bin/sdh

/// バージョン 1.2.3 のプラグインのフォルダー。Linux の x86_64 をまねる。
struct Launcher(ScriptRun);

/// SDH_RELEASE_URL に渡す取得元。まねる curl・wget は、この下のファイルを releases/ から探す。
const RELEASES: &str = "http://release.test/download";

impl Launcher {
    fn new() -> Launcher {
        let s = ScriptRun::new();
        s.copy_script("bin/sdh");
        s.files.write(".claude-plugin/plugin.json", "{\n  \"name\": \"sdh\",\n  \"version\": \"1.2.3\"\n}\n");
        s.uname("Linux", "x86_64");
        Launcher(s)
    }

    /// 実行ファイルが 1 つも無く、取得元に正しいファイルがある。
    fn with_release() -> Launcher {
        let mut l = Launcher::new();
        l.0.env("SDH_RELEASE_URL", RELEASES);
        l.downloaders(&["curl", "wget"]);
        l.release(None);
        l
    }

    /// curl・wget をまねるコマンドを置く。取得した URL を fetched.log に書く。
    fn downloaders(&self, names: &[&str]) {
        let root = self.0.files.path().to_string_lossy().replace('\\', "/");
        let body = format!(
            r#"while [ $# -gt 0 ]; do
  case "$1" in
    -o | -O) out=$2; shift 2 ;;
    --retry) shift 2 ;;
    -*) shift ;;
    *) url=$1; shift ;;
  esac
done
echo "$url" >> '{root}/fetched.log'
file='{root}/releases'/${{url#{RELEASES}/}}
[ -f "$file" ] || exit 22
cat "$file" > "$out""#
        );
        for name in names {
            self.0.tool(name, &body);
        }
    }

    /// 取得元に、実行ファイルと SHA256SUMS を置く。sums を省くと、正しいハッシュ値を書く。
    fn release(&self, sums: Option<&str>) {
        let content = "#!/usr/bin/env bash\necho released \"$@\"\n";
        let correct = format!("{}  sdh-{LINUX}\n", sha256_hex(content.as_bytes()));
        self.0.files.write(&format!("releases/v1.2.3/sdh-{LINUX}"), content);
        self.0.files.write("releases/v1.2.3/SHA256SUMS", sums.unwrap_or(&correct));
    }

    /// 自分の名前を出力する実行ファイルを置く。
    fn program(&self, rel: &str) {
        self.0.program(rel, &format!("echo {rel}"));
    }

    fn run(&self) -> Output {
        self.0.run("bin/sdh", &["version"])
    }

    fn fetched(&self) -> Vec<String> {
        let log = std::fs::read_to_string(self.0.files.join("fetched.log")).unwrap_or_default();
        log.lines().map(Into::into).collect()
    }

    fn libexec(&self) -> Vec<String> {
        self.0.files.files().into_iter().filter_map(|f| f.strip_prefix("libexec/").map(Into::into)).collect()
    }
}

/// 取得先に実行ファイルが無いときの bin/sdh の結果。
pub fn first_run_without_release() -> Output {
    let l = Launcher::with_release();
    std::fs::remove_dir_all(l.0.files.join("releases")).unwrap();
    l.run()
}

// ---- REQ-0023-01-SELECT

#[test]
fn ac_0023_01_priority() {
    let mut l = Launcher::new();
    for rel in ["given", "target/release/sdh", &format!("libexec/sdh-{LINUX}")] {
        l.program(rel);
    }
    l.0.env("SDH_BIN", l.0.files.join("given").to_string_lossy());
    let mut ran = vec![l.run().stdout];
    l.0.env("SDH_BIN", "");
    ran.push(l.run().stdout);
    l.0.files.remove("target/release/sdh");
    ran.push(l.run().stdout);
    println!("実際: 実行されたもの={ran:?}");
    assert_eq!(ran, ["given\n".to_string(), "target/release/sdh\n".into(), format!("libexec/sdh-{LINUX}\n")]);
}

#[test]
fn ac_0023_02_pass_through() {
    use std::io::Write;
    let mut l = Launcher::new();
    l.0.program("given", "printf '[%s]' \"$@\"; cat; exit 3");
    l.0.env("SDH_BIN", l.0.files.join("given").to_string_lossy());
    let mut child = l.0.command(&l.0.files.join("bin/sdh"), &["check", "a b"]);
    child.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = child.spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"x").unwrap();
    let out = output(child.wait_with_output().unwrap());
    println!("実際: 終了コード={} 標準出力={:?}", out.code, out.stdout);
    assert_eq!((out.code, out.stdout.as_str()), (3, "[check][a b]x"));
}

// ---- REQ-0023-02-TARGET

#[test]
fn ac_0023_03_six() {
    let l = Launcher::new();
    for t in TARGETS {
        l.program(&format!("libexec/{}", binary(t)));
    }
    let systems = [
        ("Linux", "x86_64"), ("Linux", "aarch64"), ("MINGW64_NT-10.0", "x86_64"), ("MSYS_NT-10.0", "arm64"), ("Darwin", "x86_64"), ("Darwin", "arm64"),
    ];
    for ((system, machine), target) in systems.into_iter().zip(TARGETS) {
        l.0.uname(system, machine);
        let out = l.run();
        println!("実際: {system} {machine}={}", out.stdout.trim());
        assert_eq!(out.stdout, format!("libexec/{}\n", binary(target)));
    }
}

#[test]
fn ac_0023_04_unsupported() {
    for (system, machine) in [("FreeBSD", "x86_64"), ("Linux", "riscv64")] {
        let mut l = Launcher::new();
        l.0.uname(system, machine);
        let without = l.run();
        println!("実際: {system} {machine} の終了コード={} 標準エラー出力={:?}", without.code, without.stderr);
        assert_eq!(without.code, 1);
        assert!(without.stderr.contains("向けの実行ファイルはありません"));
        assert!(without.stderr.contains("対応しているのは Linux・Windows・macOS の、x86_64 と ARM64 です"));
        l.program("given");
        l.0.env("SDH_BIN", l.0.files.join("given").to_string_lossy());
        let with = l.run();
        println!("実際: SDH_BIN ありの終了コード={} 標準出力={:?}", with.code, with.stdout);
        assert_eq!((with.code, with.stdout.as_str()), (0, "given\n"));
    }
}

// ---- REQ-0023-03-FETCH

#[test]
fn ac_0023_05_first_run() {
    let l = Launcher::with_release();
    let first = l.run();
    let count = l.fetched().len();
    println!("実際: 1 回目={first:?} libexec={:?} 取得の回数={count}", l.libexec());
    assert_eq!((first.code, first.stdout.as_str(), count), (0, "released version\n", 2));
    assert!(first.stderr.contains("GitHub リリースから取ってきます"));
    assert_eq!(l.libexec(), [format!("sdh-{LINUX}")]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = l.0.files.join(&format!("libexec/sdh-{LINUX}")).metadata().unwrap().permissions().mode();
        println!("実際: 実行ファイルのモード={mode:o}");
        assert_eq!(mode & 0o111, 0o111);
    }
    let second = l.run();
    println!("実際: 2 回目={second:?} 取得の回数={}", l.fetched().len());
    assert_eq!((second.code, second.stdout.as_str(), second.stderr.as_str(), l.fetched().len()), (0, "released version\n", "", 2));
}

#[test]
fn ac_0023_06_default_url() {
    let l = Launcher::new();
    // 取得する URL を知るだけなので、どのファイルにも空の内容を返す
    let log = l.0.files.join("fetched.log").to_string_lossy().replace('\\', "/");
    l.0.tool("curl", &format!("for last; do :; done; echo \"$last\" >> '{log}'; while [ \"$1\" != -o ]; do shift; done; : > \"$2\""));
    l.run();
    println!("実際: 取得した URL={:?}", l.fetched());
    let base = "https://github.com/project-sknavicona/ai-spec-ddd-harness/releases/download/v1.2.3";
    assert_eq!(set(l.fetched()), set([format!("{base}/SHA256SUMS"), format!("{base}/sdh-{LINUX}")]));
    assert_eq!(l.fetched().len(), 2);
}

#[test]
fn ac_0023_07_mismatch() {
    let zeros = "0".repeat(64);
    for (sums, expected) in [(format!("{zeros}  sdh-{LINUX}\n"), zeros.as_str()), (format!("{zeros}  sdh-other\n"), "無し")] {
        let l = Launcher::with_release();
        l.release(Some(&sums));
        let out = l.run();
        println!("実際: 終了コード={} 標準エラー出力={:?} libexec={:?}", out.code, out.stderr, l.libexec());
        let actual = sha256_hex(l.0.files.read(&format!("releases/v1.2.3/sdh-{LINUX}")).as_bytes());
        assert_eq!((out.code, out.stdout.as_str()), (1, ""));
        assert!(out.stderr.contains("SHA256SUMS と合いません") && out.stderr.contains(expected) && out.stderr.contains(&actual));
        assert!(l.libexec().is_empty());
    }
}

#[test]
fn ac_0023_08_tools() {
    let basic = ["bash", "awk", "cat", "chmod", "cut", "dirname", "head", "mkdir", "mv", "rm", "sed"];
    // sha256sum か shasum のどちらかだけを、本物の場所の違いによらず使えるようにする
    let hash = |l: &Launcher, name: &str| {
        let shift = if name == "shasum" { "[ \"$1 $2\" = '-a 256' ] || exit 2; shift 2" } else { ":" };
        let content = l.0.files.read(&format!("releases/v1.2.3/sdh-{LINUX}"));
        l.0.tool(name, &format!("{shift}; echo \"{}  $1\"", sha256_hex(content.as_bytes())));
    };
    let start = |downloader: &[&str], hash_tool: &str| {
        let mut l = Launcher::with_release();
        for name in ["curl", "wget"] {
            l.0.remove_tool(name);
        }
        l.downloaders(downloader);
        hash(&l, hash_tool);
        l.0.only_tools(&basic);
        l
    };
    for (case, l) in [("wget だけ", start(&["wget"], "sha256sum")), ("shasum だけ", start(&["curl"], "shasum"))] {
        let out = l.run();
        println!("実際: {case}={out:?}");
        assert_eq!((out.code, out.stdout.as_str()), (0, "released version\n"), "{case}");
    }
    let l = start(&[], "sha256sum");
    let out = l.run();
    println!("実際: curl も wget も無い={out:?}");
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("実行ファイルを取ってくるのに curl か wget が要ります"));
}

#[test]
fn ac_0023_09_not_found() {
    let l = Launcher::with_release();
    std::fs::remove_dir_all(l.0.files.join("releases")).unwrap();
    let out = l.run();
    println!("実際: 終了コード={} 標準エラー出力={:?} libexec={:?}", out.code, out.stderr, l.libexec());
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains(&format!("取ってこられませんでした（{RELEASES}/v1.2.3/sdh-{LINUX}）")));
    assert!(out.stderr.contains(&format!("/libexec/sdh-{LINUX} に置く")) && out.stderr.contains("SDH_BIN"));
    assert!(l.libexec().is_empty());
}

// ---- REQ-0023-04-CONCURRENT

#[test]
fn ac_0023_10_parallel() {
    let l = Launcher::with_release();
    let outs: Vec<Output> = std::thread::scope(|s| {
        let runs: Vec<_> = (0..8).map(|_| s.spawn(|| l.run())).collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let results: Vec<(i32, &str)> = outs.iter().map(|o| (o.code, o.stdout.as_str())).collect();
    println!("実際: 8 個の結果={results:?} libexec={:?}", l.libexec());
    assert_eq!(results, [(0, "released version\n"); 8]);
    assert_eq!(l.libexec(), [format!("sdh-{LINUX}")]);
}

// ---- REQ-0023-05-SHIM

fn modified(path: &Path) -> SystemTime {
    path.metadata().and_then(|m| m.modified()).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// 更新時刻を過去にする。書き直したことを、時刻の細かさによらずに見つけるため。
fn make_old(path: &Path) -> SystemTime {
    let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    std::fs::File::options().write(true).open(path).and_then(|f| f.set_modified(old)).unwrap();
    old
}

#[test]
fn ac_0023_11_created() {
    let l = Launcher::new();
    l.program(&format!("libexec/sdh-{LINUX}"));
    let first = l.run();
    let placed = l.0.data_home().join("sdh/bin/sdh");
    let second = finish(l.0.command(&placed, &["version"]));
    println!("実際: 1 回目={first:?} 置かれた sdh={second:?}");
    assert_eq!((first.code, &first), (0, &second));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = placed.metadata().unwrap().permissions().mode();
        println!("実際: 置かれた sdh のモード={mode:o}");
        assert_ne!(mode & 0o100, 0);
    }
}

#[test]
fn ac_0023_12_moved() {
    let (p1, mut p2) = (Launcher::new(), Launcher::new());
    p2.0.env("XDG_DATA_HOME", p1.0.data_home().to_string_lossy());
    for l in [&p1, &p2] {
        l.program(&format!("libexec/sdh-{LINUX}"));
    }
    let placed = p1.0.data_home().join("sdh/bin/sdh");
    let target = |l: &Launcher| {
        // Windows では、bash の中のパスの書き方が違うので、フォルダーの名前だけを比較する
        let root = l.0.files.path().file_name().unwrap().to_string_lossy().into_owned();
        std::fs::read_to_string(&placed).unwrap().contains(&format!("{root}/bin/sdh\""))
    };
    p1.run();
    assert!(target(&p1) && !target(&p2));
    p2.run();
    println!("実際: 1 回目に指しているのが p2 か={}", target(&p2));
    assert!(target(&p2) && !target(&p1));
    let before = make_old(&placed);
    p2.run();
    println!("実際: 2 回目に更新時刻が変わったか={}", modified(&placed) != before);
    assert_eq!(modified(&placed), before);
}

#[test]
fn ac_0023_13_unwritable() {
    let mut l = Launcher::new();
    l.program(&format!("libexec/sdh-{LINUX}"));
    l.0.files.write("data", "");
    l.0.env("XDG_DATA_HOME", l.0.files.join("data").to_string_lossy());
    let out = l.run();
    println!("実際: {out:?}");
    assert_eq!(out, Output { code: 0, stdout: format!("libexec/sdh-{LINUX}\n"), stderr: String::new() });
}

// ---- REQ-0023-06-WINDOWS-SHIM

#[test]
fn ac_0023_14_exe_copy() {
    let l = Launcher::new();
    l.0.uname("MINGW64_NT-10.0", "x86_64");
    l.program("libexec/sdh-x86_64-pc-windows-gnu.exe");
    let source = l.0.files.join("libexec/sdh-x86_64-pc-windows-gnu.exe");
    let copy = l.0.data_home().join("sdh/bin/sdh.exe");
    l.run();
    let same = std::fs::read(&copy).unwrap() == std::fs::read(&source).unwrap();
    println!("実際: 1 回目に同じ内容の sdh.exe があるか={same}");
    assert!(same);
    let before = make_old(&copy);
    l.run();
    println!("実際: 2 回目にコピーしたか={}", modified(&copy) != before);
    assert_eq!(modified(&copy), before);
    make_old(&source);
    l.run();
    println!("実際: 3 回目にコピーしたか={}", modified(&copy) != before);
    assert_ne!(modified(&copy), before);
}

#[test]
fn ac_0023_15_linux_none() {
    let l = Launcher::new();
    l.program(&format!("libexec/sdh-{LINUX}"));
    l.run();
    let folder = l.0.data_home().join("sdh/bin");
    let names: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name()).collect();
    println!("実際: 置かれたファイル={names:?}");
    assert_eq!(names, ["sdh"]);
}

// ---- REQ-0023-07-SETUP

#[test]
fn ac_0023_16_path_mark() {
    let place = "${XDG_DATA_HOME:-$HOME/.local/share}/sdh/bin";
    let mark = "# sdh（ai-spec-ddd-harness）：端末で sdh を打つため";
    let (skill, script) = (repo_file("skills/sdh-setup/SKILL.md"), repo_file("bin/sdh"));
    let marked = skill.lines().any(|l| l.trim() == mark);
    let placed = script.lines().any(|l| !l.trim_start().starts_with('#') && l.contains(place));
    println!("実際: SKILL.md に場所があるか={} 目印の行があるか={marked} bin/sdh が置く場所か={placed}", skill.contains(place));
    assert!(skill.contains(place) && marked && placed);
}

// ---- REQ-0023-08-BUILD

/// scripts/build-dist.sh を動かす、小さな Rust のリポジトリ。
#[cfg(target_os = "linux")]
fn build_repository() -> ScriptRun {
    let s = ScriptRun::new();
    s.copy_script("scripts/build-dist.sh");
    s.files.write("Cargo.toml", "[package]\nname = \"sdh\"\nversion = \"1.2.3\"\n").write("Cargo.lock", "version = 4\n");
    s.files.write("src/main.rs", "fn main() {}\n").write("docs/a.md", "# a\n").write(".gitignore", "/libexec/\n/target/\n");
    s.files.write(".claude-plugin/plugin.json", "{\n  \"name\": \"sdh\",\n  \"version\": \"1.2.3\"\n}\n");
    s.files.init_git("dev@example.com").commit_all("1");
    s.tool("rustup", ":");
    s.tool("cargo", "t=${!#}; exe=; case $t in *windows*) exe=.exe ;; esac\nmkdir -p \"target/$t/release\" && echo \"built $t\" > \"target/$t/release/sdh$exe\"");
    s
}

#[cfg(target_os = "linux")]
fn libexec(s: &ScriptRun) -> BTreeSet<String> {
    set(s.files.files().iter().filter_map(|f| f.strip_prefix("libexec/")))
}

#[cfg(target_os = "linux")]
#[test]
fn ac_0023_17_all_targets() {
    let s = build_repository();
    let out = s.run("scripts/build-dist.sh", &[]);
    println!("実際: 終了コード={} libexec={:?}", out.code, libexec(&s));
    assert_eq!(out.code, 0, "{}", out.stderr);
    let binaries = set(TARGETS.map(binary));
    assert_eq!(libexec(&s), &binaries | &set(["SHA256SUMS", "BUILD-INFO"]));
    let info = s.files.read("libexec/BUILD-INFO");
    println!("実際: BUILD-INFO={info:?}");
    let tree = s.files.git(&["ls-tree", "HEAD", "src", "Cargo.toml", "Cargo.lock"]);
    let source = sdh::foundation::domain::digest::blob_id(format!("{tree}\n").as_bytes());
    assert_eq!(info, format!("version: 1.2.3\ncommit: {}\nsource: {source}\n", s.files.git(&["rev-parse", "HEAD"])));
    let sums = s.files.read("libexec/SHA256SUMS");
    println!("実際: SHA256SUMS={sums:?}");
    let expected = binaries.iter().map(|b| format!("{}  {b}", sha256_hex(s.files.read(&format!("libexec/{b}")).as_bytes())));
    assert_eq!(set(sums.lines()), set(expected));
}

#[cfg(target_os = "linux")]
#[test]
fn ac_0023_18_one_target() {
    let s = build_repository();
    let one = s.run("scripts/build-dist.sh", &["--target", "x86_64-apple-darwin"]);
    println!("実際: 1 つ目の終了コード={} libexec={:?}", one.code, libexec(&s));
    assert_eq!((one.code, libexec(&s)), (0, set(["sdh-x86_64-apple-darwin"])));
    let wrong = s.run("scripts/build-dist.sh", &["--target", "foo"]);
    println!("実際: 2 つ目の終了コード={} 標準エラー出力={:?}", wrong.code, wrong.stderr);
    assert_eq!(wrong.code, 1);
    assert!(wrong.stderr.contains("ターゲットは次のどれかです") && TARGETS.iter().all(|t| wrong.stderr.contains(t)));
}

#[cfg(target_os = "linux")]
#[test]
fn ac_0023_19_dirty() {
    let s = build_repository();
    s.files.write("src/main.rs", "fn main() { }\n");
    for args in [&[][..], &["--target", "x86_64-apple-darwin"], &["--info"]] {
        let out = s.run("scripts/build-dist.sh", args);
        println!("実際: {args:?} の終了コード={} 標準エラー出力={:?}", out.code, out.stderr);
        assert_eq!(out.code, 1);
        assert!(out.stderr.contains("コミットしていない変更があります"));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn ac_0023_20_check() {
    let s = build_repository();
    assert_eq!(s.run("scripts/build-dist.sh", &[]).code, 0);
    let check = || s.run("scripts/build-dist.sh", &["--check"]).code;
    let mut codes = vec![check()];
    s.files.write("docs/a.md", "# b\n").commit_all("docs だけ");
    codes.push(check());
    s.files.write("src/main.rs", "fn main() { }\n").commit_all("src");
    codes.push(check());
    s.files.git(&["reset", "-q", "--hard", "HEAD~1"]);
    assert_eq!(check(), 0);
    s.files.remove("libexec/BUILD-INFO");
    codes.push(check());
    println!("実際: 終了コード={codes:?}");
    assert_eq!(codes, [0, 0, 1, 1]);
}

// ---- REQ-0023-09-VERSION

/// `name = "sdh"` のある表の version。
fn cargo_version(file: &str, table: &str) -> String {
    let (text, table) = (repo_file(file), format!("{table}\n"));
    let sections = text.split(&table).skip(1);
    let own = sections.filter(|s| s.lines().any(|l| l == "name = \"sdh\"")).find_map(|s| s.lines().find_map(|l| l.strip_prefix("version = ")));
    own.unwrap_or_else(|| panic!("{file} に sdh の version がありません")).trim_matches('"').to_string()
}

#[test]
fn ac_0023_21_same_version() {
    let versions = [plugin_version(), cargo_version("Cargo.toml", "[package]"), cargo_version("Cargo.lock", "[[package]]")];
    println!("実際: plugin.json・Cargo.toml・Cargo.lock のバージョン={versions:?}");
    let parts: Vec<&str> = versions[0].split('.').collect();
    assert!(parts.len() == 3 && parts.iter().all(|p| p.parse::<u32>().is_ok()));
    assert!(versions.iter().all(|v| *v == versions[0]));
    let out = Workspace::empty().sdh(&["version"]);
    println!("実際: sdh version={:?}", out.stdout);
    assert_eq!((out.code, out.stdout), (0, format!("sdh {}\n", versions[0])));
}

#[test]
fn ac_0023_22_plugin_names() {
    let (plugin, market) = (json(".claude-plugin/plugin.json"), json(".claude-plugin/marketplace.json"));
    let text = |v: &JsonValue, key: &str| v.get(key).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    let plugins: Vec<(String, String)> =
        market.get("plugins").and_then(|p| p.as_array()).expect("plugins").iter().map(|p| (text(p, "name"), text(p, "source"))).collect();
    println!("実際: plugin.json の name={} marketplace.json の name={} plugins={plugins:?}", text(&plugin, "name"), text(&market, "name"));
    assert_eq!((text(&plugin, "name").as_str(), text(&market, "name").as_str()), ("sdh", "ai-spec-ddd-harness"));
    assert_eq!(plugins, [("sdh".to_string(), "./".to_string())]);
    let package = repo_file("Cargo.toml").lines().find_map(|l| l.strip_prefix("name = ").map(str::to_string));
    println!("実際: Cargo.toml のパッケージ名={package:?}");
    assert_eq!(package.as_deref(), Some("\"sdh\""));
}

/// ワークフローの cargo install の --tag の値。
pub fn installed_tags(rel: &str) -> Vec<String> {
    let text = repo_file(rel);
    let installs = text.lines().filter(|l| l.contains("cargo install") && !l.trim_start().starts_with('#'));
    installs.map(|l| l.split("--tag ").nth(1).and_then(|t| t.split_whitespace().next()).unwrap_or("（--tag なし）").to_string()).collect()
}

#[test]
fn ac_0023_32_template_tag() {
    let expected = format!("v{}", plugin_version());
    let mut wrong = vec![];
    for rel in ["templates/github/sdh.yml", "templates/github/sdh-external.yml", "templates/github/sdh-environment.yml"] {
        let tags = installed_tags(rel);
        println!("実際: {rel} のタグ={tags:?}");
        assert!(!tags.is_empty(), "{rel} に cargo install がありません");
        wrong.extend(tags.into_iter().filter(|t| *t != expected).map(|t| format!("{rel}: {t}")));
    }
    assert!(wrong.is_empty(), "plugin.json のバージョン（{expected}）と違うタグ: {wrong:?}");
}

// ---- REQ-0023-10-PLAN・REQ-0023-11-RELEASE

const BUILD_DIST: &str = ".github/workflows/build-dist.yml";

/// gh をまねるコマンドを置く。release download は、files の released があればそれを返す。ほかは引数を gh.log に 1 行ずつ書く。
#[cfg(target_os = "linux")]
fn fake_gh(s: &ScriptRun) {
    let root = s.files.path().to_string_lossy().into_owned();
    s.tool(
        "gh",
        &format!(
            r#"if [ "$1 $2" = "release download" ]; then
  [ "$3" = v1.2.3 ] && [ -f '{root}/released' ] || exit 1
  while [ "$1" != --output ]; do shift; done
  cp '{root}/released' "$2"
  exit
fi
echo "== $1 $2" >> '{root}/gh.log'; shift 2
while [ $# -gt 0 ]; do
  if [ "$1" = --body-file ]; then cp "$2" '{root}/gh-body.log'; fi
  echo "$1" >> '{root}/gh.log'; shift
done"#
        ),
    );
}

/// plan の判定のスクリプトを実行し、結果と、GITHUB_OUTPUT の release の値を返す。
#[cfg(target_os = "linux")]
fn plan(branch: &str, prepare: impl Fn(&ScriptRun)) -> (Output, Option<String>) {
    let mut s = build_repository();
    fake_gh(&s);
    prepare(&s);
    s.env("GITHUB_REF", format!("refs/heads/{branch}"));
    s.env("GITHUB_OUTPUT", s.files.join("output").to_string_lossy());
    let out = s.step(&step_with(job(&yaml(BUILD_DIST), "plan"), "GITHUB_OUTPUT"));
    let written = std::fs::read_to_string(s.files.join("output")).unwrap_or_default();
    (out, written.lines().find_map(|l| l.strip_prefix("release=").map(Into::into)))
}

/// 今のソースと同じ BUILD-INFO のリリースを置く。
#[cfg(target_os = "linux")]
fn release_same_source(s: &ScriptRun) {
    assert_eq!(s.run("scripts/build-dist.sh", &[]).code, 0);
    s.files.write("released", s.files.read("libexec/BUILD-INFO"));
}

#[cfg(target_os = "linux")]
fn release_other_source(s: &ScriptRun) {
    s.files.write("released", format!("version: 1.2.3\ncommit: {0}\nsource: {0}\n", "0".repeat(40)));
}

#[cfg(target_os = "linux")]
#[test]
fn ac_0023_23_decide() {
    let results = [plan("main", |_| {}), plan("feature", |_| {}), plan("main", release_same_source)];
    let got: Vec<(i32, Option<&str>)> = results.iter().map(|(o, r)| (o.code, r.as_deref())).collect();
    println!("実際: 終了コードと release={got:?}");
    assert_eq!(got, [(0, Some("true")), (0, Some("false")), (0, Some("false"))]);
}

#[cfg(target_os = "linux")]
#[test]
fn ac_0023_24_fail() {
    let other_version = |s: &ScriptRun| {
        s.files.write(".claude-plugin/plugin.json", "{\n  \"version\": \"1.2.4\"\n}\n");
    };
    let results = [
        (plan("main", release_other_source), "版を上げてください"),
        (plan("feature", release_other_source), "版を上げてください"),
        (plan("main", other_version), "そろっていません"),
    ];
    for ((out, release), message) in results {
        println!("実際: 終了コード={} release={release:?} 標準エラー出力={:?}", out.code, out.stderr);
        assert_eq!(out.code, 1);
        assert!(out.stderr.contains(message));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn ac_0023_25_assets() {
    let mut s = build_repository();
    fake_gh(&s);
    for t in TARGETS {
        s.files.write(&format!("libexec/{}", binary(t)), t);
    }
    s.env("VERSION", "1.2.3");
    s.env("GITHUB_SHA", "0123456789abcdef");
    let out = s.step(&step_with(job(&yaml(BUILD_DIST), "release"), "gh release create"));
    let log = s.files.read("gh.log");
    println!("実際: 終了コード={} gh の引数={log:?}", out.code);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let args: Vec<&str> = log.lines().collect();
    assert_eq!(args.iter().filter(|a| a.starts_with("== ")).collect::<Vec<_>>(), [&"== release create"]);
    assert_eq!(args[1], "v1.2.3");
    let attached = set(args.iter().filter_map(|a| a.strip_prefix("libexec/")));
    println!("実際: 添付={attached:?}");
    assert_eq!(attached, &set(TARGETS.map(binary)) | &set(["SHA256SUMS", "BUILD-INFO"]));
    let at = args.iter().position(|a| *a == "--target").expect("--target がありません");
    println!("実際: --target={}", args[at + 1]);
    assert_eq!(args[at + 1], "0123456789abcdef");
}

fn values(n: Option<&Node>) -> Vec<String> {
    n.into_iter().flat_map(|n| &n.content).map(|v| v.value.clone()).collect()
}

/// scripts/build-dist.sh のターゲットの一覧。
fn build_script_targets() -> BTreeSet<String> {
    let script = repo_file("scripts/build-dist.sh");
    let list = script.lines().find_map(|l| l.strip_prefix("targets=\"")).expect("targets がありません");
    set(list.trim_end_matches('"').split(' '))
}

#[test]
fn ac_0023_26_same_targets() {
    let workflow = yaml(BUILD_DIST);
    let matrix = job(&workflow, "build").get("strategy").and_then(|s| s.get("matrix")).and_then(|m| m.get("target"));
    let matrix = set(values(matrix));
    // bin/sdh が選べるものは、uname の組み合わせごとに、取得しようとしたファイルの名前から求める
    let mut launcher = BTreeSet::new();
    for system in ["Linux", "Darwin", "MINGW64_NT-10.0", "MSYS_NT-10.0", "CYGWIN_NT-10.0", "CLANG64_NT-10.0", "UCRT64_NT-10.0", "FreeBSD"] {
        for machine in ["x86_64", "amd64", "arm64", "aarch64", "riscv64", "i686"] {
            let l = Launcher::with_release();
            std::fs::remove_dir_all(l.0.files.join("releases")).unwrap();
            l.0.files.write("releases/v1.2.3/SHA256SUMS", "");
            l.0.uname(system, machine);
            l.run();
            let names = l.fetched().into_iter().filter_map(|u| u.split_once("/sdh-").map(|(_, t)| t.trim_end_matches(".exe").to_string()));
            launcher.extend(names);
        }
    }
    println!("実際: build の matrix={matrix:?}\n実際: build-dist.sh={:?}\n実際: bin/sdh={launcher:?}", build_script_targets());
    assert_eq!([&matrix, &build_script_targets(), &launcher], [&set(TARGETS); 3]);
    let needs = values(job(&workflow, "release").get("needs"));
    println!("実際: release の needs={needs:?}");
    assert_eq!(set(needs), set(["plan", "build"]));
}

// ---- REQ-0023-12-REPOSITORY

#[test]
fn ac_0023_27_tracked() {
    let git = |args: &[&str]| sdh::foundation::infrastructure::git::run(repo_root(), args);
    // check-ignore は、ファイルが無くても同じ結果になる。リポジトリにファイルを置かずに調べる
    let ignored = git(&["check-ignore", "libexec/sdh-x86_64-unknown-linux-musl"]);
    println!("実際: 無視されるもの={ignored:?}");
    assert_eq!(ignored.as_deref(), Ok("libexec/sdh-x86_64-unknown-linux-musl"));
    let tracked = git(&["ls-files", "libexec"]);
    println!("実際: 管理しているファイル={tracked:?}");
    assert_eq!(tracked.as_deref(), Ok(""));
    for file in ["bin/sdh", "scripts/build-dist.sh"] {
        let (mode, eol) = (git(&["ls-files", "-s", file]).unwrap(), git(&["check-attr", "eol", file]).unwrap());
        println!("実際: {file} のモード={mode:?} 属性={eol:?}");
        assert!(mode.starts_with("100755 "));
        assert_eq!(eol, format!("{file}: eol: lf"));
    }
}

// ---- REQ-0023-13-TEMPLATES

const CI_TEMPLATE: &str = "templates/github/sdh.yml";
const EXTERNAL_TEMPLATE: &str = "templates/github/sdh-external.yml";

/// ワークフローの手順 1 つにある sdh の呼び出し。
pub struct Call {
    invocation: Invocation,
    run: String,
    /// if の条件。
    condition: String,
    /// 失敗しても、続きの手順を動かすか。
    may_fail: bool,
}

pub fn calls(job: &Node) -> Vec<Call> {
    let mut out = vec![];
    for step in job.get("steps").into_iter().flat_map(|s| &s.content) {
        let text = |key: &str| step.get(key).map_or(String::new(), |v| v.value.clone());
        let run = text("run");
        for line in run.lines() {
            for invocation in invocations(line) {
                let may_fail = line.contains("||") || step.get("continue-on-error").is_some();
                out.push(Call { invocation, run: run.clone(), condition: text("if"), may_fail });
            }
        }
    }
    out
}

/// ワークフローの run にある呼び出しを、文書と同じ方法で検査する。
pub fn assert_real_calls(rel: &str, calls: &[Call]) {
    let code: String = calls.iter().map(|c| c.run.trim_end().to_string() + "\n").collect();
    let doc = ProcedureDocument::parse(rel, &format!("```\n{code}```\n"));
    let list = actual_commands();
    let found: Vec<String> = unknown_commands(&doc, &list).into_iter().chain(unknown_options(&doc, &list)).map(|f| f.to_string()).collect();
    println!("実際: {rel} の一覧に無い呼び出し={found:?}");
    assert!(found.is_empty());
}

#[test]
fn ac_0023_28_ci_template() {
    let workflow = yaml(CI_TEMPLATE);
    let triggers: BTreeSet<String> = workflow.get("on").expect("on がありません").pairs().map(|(k, _)| k.value.clone()).collect();
    println!("実際: 起動の条件={triggers:?}");
    assert_eq!(triggers, set(["push", "pull_request"]));
    let job = job(&workflow, "sdh");
    let steps = &job.get("steps").unwrap().content;
    let uses = |name: &str| steps.iter().find(|s| s.get("uses").is_some_and(|u| u.value.starts_with(name))).unwrap_or_else(|| panic!("{name} がありません"));
    let depth = uses("actions/checkout@").get("with").and_then(|w| w.get("fetch-depth")).map(|d| d.value.as_str());
    println!("実際: fetch-depth={depth:?}");
    assert_eq!(depth, Some("0"));

    let calls = calls(job);
    let shown: Vec<(String, Vec<String>, bool)> = calls.iter().map(|c| (c.invocation.name(), c.invocation.options.clone(), c.may_fail)).collect();
    println!("実際: 呼び出しと、失敗しても続けるか={shown:?}");
    let call = |name: &str, options: &[&str], may_fail: bool| (name.to_string(), options.iter().map(|o| o.to_string()).collect::<Vec<_>>(), may_fail);
    assert_eq!(
        shown,
        [call("check", &["today"], false), call("check", &["today", "format"], true), call("ci signoffs", &[], false), call("recheck", &["n"], false)]
    );
    assert!(calls[1].run.contains("--format sarif") && calls[3].run.trim() == "sdh recheck --n 10");
    let upload = uses("github/codeql-action/upload-sarif@").get("if").map(|c| c.value.as_str());
    println!("実際: SARIF を出すステップの if={:?} アップロードするステップの if={upload:?}", calls[1].condition);
    assert_eq!((calls[1].condition.as_str(), upload), ("always()", Some("always()")));
    assert_real_calls(CI_TEMPLATE, &calls);
}

/// 外部の仕様書のある案件と、curl・gh・sdh を用意する。curl は、URL を「fetched <URL>」と書いたファイルを返す。
#[cfg(target_os = "linux")]
fn external_project(externals: &[(&str, &str, &str)]) -> ScriptRun {
    let mut s = ScriptRun::new();
    let mut map = "format: sdh/context-map@1\ncontexts:\n  - name: ordering\n    title: 注文\n".to_string();
    for (name, source, snapshot) in externals {
        let digest = sha256_hex(b"old\n");
        map.push_str(&format!(
            "  - name: {name}\n    title: 外部\n    external:\n      provider: {name} 社\n      version: \"1\"\n      snapshot: {snapshot}\n      source: {source}\n      digest: sha256:{digest}\n"
        ));
        if !snapshot.starts_with("..") {
            s.files.write(snapshot, "old\n");
        }
    }
    s.files.write("spec/strategic/context-map.yaml", map).write("spec/harness.yaml", "format: sdh/harness@1\n");
    s.files.write("spec/field.yaml", "format: sdh/field@1\ncontexts: [ordering]\nlaws: [builtin/*]\n");
    let root = s.files.path().to_string_lossy().into_owned();
    s.files.write(".gitignore", "*.log\n").init_git("dev@example.com").commit_all("案件");
    fake_gh(&s);
    s.tool("sdh", &format!("exec '{}' \"$@\"", env!("CARGO_BIN_EXE_sdh")));
    s.tool("curl", &format!("for url; do :; done; echo \"$url\" >> '{root}/fetched.log'; while [ \"$1\" != -o ]; do shift; done; echo \"fetched $url\" > \"$2\""));
    s.env("GH_TOKEN", "dummy");
    s
}

#[cfg(target_os = "linux")]
fn external_step(s: &ScriptRun, text: &str) -> Output {
    let workflow = yaml(EXTERNAL_TEMPLATE);
    let refresh = job(&workflow, "refresh");
    assert_real_calls(EXTERNAL_TEMPLATE, &calls(refresh));
    s.step(&step_with(refresh, text))
}

#[cfg(target_os = "linux")]
#[test]
fn ac_0023_29_external_template() {
    let s = external_project(&[
        ("payment", "https://example.com/payment.yaml", "spec/external/payment.yaml"),
        ("shared", "smb://files/shared.yaml", "spec/external/shared.yaml"),
        ("legacy", "https://example.com/legacy.yaml", "../legacy.yaml"),
    ]);
    let out = external_step(&s, "curl");
    let fetched = std::fs::read_to_string(s.files.join("fetched.log")).unwrap_or_default();
    println!("実際: 終了コード={} 取得した URL={fetched:?} 標準エラー出力={:?}", out.code, out.stderr);
    assert_eq!((out.code, fetched.as_str()), (0, "https://example.com/payment.yaml\n"));
    let copies = [s.files.read("spec/external/payment.yaml"), s.files.read("spec/external/shared.yaml")];
    println!("実際: コピーの内容={copies:?}");
    assert_eq!(copies, ["fetched https://example.com/payment.yaml\n", "old\n"]);

    s.files.git(&["checkout", "-q", "--", "spec/external"]);
    let out = external_step(&s, "gh pr create");
    println!("実際: 差分が無いときの終了コード={} gh の呼び出し={}", out.code, s.files.join("gh.log").exists());
    assert_eq!(out.code, 0);
    assert!(!s.files.join("gh.log").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn ac_0023_33_external_pr() {
    let s = external_project(&[("payment", "https://example.com/payment.yaml", "spec/external/payment.yaml")]);
    let remote = Workspace::empty();
    remote.git(&["init", "-q", "--bare"]);
    s.files.git(&["remote", "add", "origin", &remote.path().to_string_lossy()]);
    s.files.write("spec/external/payment.yaml", "new\n");
    let check = s.files.sdh(&["check"]);
    let list = s.files.sdh(&["external", "list"]);
    println!("実際: sdh check の終了コード={} sdh external list の出力={:?}", check.code, list.stdout);
    let out = external_step(&s, "gh pr create");
    println!("実際: 終了コード={} 標準エラー出力={:?}", out.code, out.stderr);
    assert_eq!(out.code, 0);
    // 日付は、スクリプトが作ったコミットの時刻（UTC）から求める
    let stamp: i64 = s.files.git(&["log", "-1", "--format=%ct"]).parse().unwrap();
    let day = chrono::DateTime::from_timestamp(stamp, 0).unwrap().format("%Y%m%d").to_string();
    let branch = remote.git(&["for-each-ref", "--format=%(refname:short)", "refs/heads"]);
    println!("実際: push 先のブランチ={branch}");
    assert_eq!(branch, format!("sdh-external/{day}"));
    let changed = remote.git(&["show", "--name-only", "--format=", &branch]);
    println!("実際: コミットで変わったファイル={changed:?}");
    assert_eq!(changed, "spec/external/payment.yaml");
    let log = s.files.read("gh.log");
    println!("実際: gh の引数={log:?}");
    assert_eq!(log.lines().filter(|l| l.starts_with("== ")).collect::<Vec<_>>(), ["== pr create"]);
    let body = s.files.read("gh-body.log");
    println!("実際: 本文={body:?}");
    assert_eq!(check.code, 1, "sdh check が不合格になる案件が要ります");
    assert!(!list.stdout.trim().is_empty() && body.contains(list.stdout.trim()));
    assert!(!check.stdout.trim().is_empty() && body.contains(check.stdout.trim()));
}

#[test]
fn ac_0023_34_external_trigger() {
    let workflow = yaml(EXTERNAL_TEMPLATE);
    let on = workflow.get("on").expect("on がありません");
    let triggers: Vec<&str> = on.pairs().map(|(k, _)| k.value.as_str()).collect();
    let crons: Vec<&str> = on.get("schedule").into_iter().flat_map(|s| &s.content).filter_map(|c| c.get("cron")).map(|c| c.value.as_str()).collect();
    let permissions: BTreeMap<&str, &str> = workflow.get("permissions").expect("permissions").pairs().map(|(k, v)| (k.value.as_str(), v.value.as_str())).collect();
    println!("実際: 起動の条件={triggers:?} cron={crons:?} 権限={permissions:?}");
    assert_eq!(set(triggers), set(["schedule", "workflow_dispatch"]));
    assert_eq!(crons, ["0 0 * * 1"]);
    assert_eq!(permissions, BTreeMap::from([("contents", "write"), ("pull-requests", "write")]));
}

#[test]
fn ac_0023_30_codeowners() {
    let text = repo_file("templates/github/CODEOWNERS");
    let owners: BTreeMap<&str, Vec<&str>> = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| (l.split_whitespace().next().unwrap(), l.split_whitespace().skip(1).collect()))
        .collect();
    println!("実際: パスと所有者={owners:?}");
    let paths = [
        "/spec/approvals/", "/spec/examinations/", "/spec/acceptances.yaml", "/spec/harness.yaml", "/spec/delegations.yaml", "/spec/panels/",
        "/spec/reviews/", "/.sdh/attest/", "/.sdh/env/", "/.github/workflows/", "/.github/CODEOWNERS",
    ];
    assert!(paths.iter().all(|p| owners.get(p) == Some(&vec!["@owner"])));
}

#[test]
fn ac_0023_31_ssa_laws() {
    let w = Workspace::empty();
    w.write("spec/laws.yaml", repo_file("templates/ssa-laws.yaml")).write("spec/harness.yaml", "format: sdh/harness@1\n");
    w.write(
        "spec/strategic/context-map.yaml",
        "format: sdh/context-map@1\ncontexts:\n  - { name: ordering, title: 注文, role: stellar-core, layers: [domain] }\n  - { name: payment, title: 決済, role: orbital, layers: [domain] }\n",
    );
    w.write(
        "spec/field.yaml",
        "format: sdh/field@1\ncontexts: [ordering, payment]\nlaws: [builtin/*, project/*]\ncode:\n  include: [src/**]\n  readers:\n    - { lang: go, by: telescope }\n  contexts:\n    - { match: \"src/ordering/domain/**\", context: ordering, layer: domain }\n    - { match: \"src/payment/domain/**\", context: payment, layer: domain }\n",
    );
    w.write("go.mod", "module example.com/shop\n\ngo 1.24\n");
    w.write("src/ordering/domain/order.go", "package domain\n\ntype Order struct{}\n");
    w.write("src/payment/domain/pay.go", "package domain\n\nimport ordering \"example.com/shop/src/ordering/domain\"\n\ntype Payment struct{ Order ordering.Order }\n");
    let out = w.sdh(&["check", "--format", "json"]);
    let report = json_read::parse(&out.stdout).unwrap_or_else(|e| panic!("JSON ではありません（{e}）: {out:?}"));
    let findings = report.get("findings").and_then(|f| f.as_array()).expect("findings");
    let of = |key: &str, test: &dyn Fn(&str) -> bool| findings.iter().filter(|f| f.get(key).and_then(|v| v.as_str()).is_some_and(test)).count();
    let (law, shape) = (of("law", &|l| l == "LAW-0901"), of("at", &|p| p.starts_with("spec/laws.yaml")));
    println!("実際: LAW-0901 の指摘={law} laws.yaml の指摘={shape}");
    assert!(law >= 1 && shape == 0, "{}", out.stdout);
}

// ---- FEAT-0024 REQ-0024-10-PLATFORM

/// テストを実行するジョブの、ターゲットと実行環境の名前。
fn test_jobs(workflows: &[Node]) -> Vec<(String, String)> {
    let mut out = vec![];
    for job in workflows.iter().filter_map(|w| w.get("jobs")).flat_map(|j| j.pairs().map(|(_, v)| v)) {
        let runs = |s: &Node| s.get("run").is_some_and(|r| r.value.lines().any(|l| l.trim_start().starts_with("cargo test")));
        if !job.get("steps").is_some_and(|s| s.content.iter().any(runs)) || job.get("runs-on").is_none_or(|r| r.value != "${{ matrix.runner }}") {
            continue;
        }
        let include = job.get("strategy").and_then(|s| s.get("matrix")).and_then(|m| m.get("include"));
        for entry in include.into_iter().flat_map(|i| &i.content) {
            let text = |key: &str| entry.get(key).map_or(String::new(), |v| v.value.clone());
            out.push((text("target"), text("runner")));
        }
    }
    out
}

/// GitHub の実行環境の OS と CPU を、ターゲットの名前の一部で返す。
/// https://docs.github.com/en/actions/reference/runners/github-hosted-runners（2026-12-24 に確認）
fn runner_platform(runner: &str) -> Option<(&'static str, &'static str)> {
    Some(match runner {
        "ubuntu-24.04" => ("linux", "x86_64"),
        "ubuntu-24.04-arm" => ("linux", "aarch64"),
        "windows-2025" => ("windows", "x86_64"),
        "windows-11-arm" => ("windows", "aarch64"),
        "macos-15-intel" => ("apple", "x86_64"),
        "macos-15" => ("apple", "aarch64"),
        _ => return None,
    })
}

/// 環境の一覧と、ビルドのターゲット・テストを実行するジョブとの違い。
fn environment_problems(list: &Node, built: &BTreeSet<String>, jobs: &[(String, String)]) -> Vec<String> {
    let mut out = vec![];
    let mut listed = BTreeSet::new();
    for e in list.get("environments").into_iter().flat_map(|e| &e.content) {
        let text = |key: &str| e.get(key).map_or("", |v| v.value.trim());
        let target = text("target");
        if !listed.insert(target.to_string()) {
            out.push(format!("{target} が 2 つあります"));
        }
        let runs = jobs.iter().any(|(t, r)| t == target && runner_platform(r).is_some_and(|(os, cpu)| target.contains(os) && target.starts_with(cpu)));
        match text("check") {
            "test" if !runs => out.push(format!("{target} のテストを、その OS と CPU で実行するジョブがありません")),
            "test" => {}
            "build-only" if text("reason").is_empty() => out.push(format!("{target} をテストしない理由がありません")),
            "build-only" => {}
            other => out.push(format!("{target} の確認の方法が test でも build-only でもありません: {other}")),
        }
    }
    for (name, other) in [("6 つのターゲット", &set(TARGETS)), ("scripts/build-dist.sh", built)] {
        if listed != *other {
            out.push(format!("一覧が {name} と違います"));
        }
    }
    out
}

#[test]
fn ac_0024_28_list() {
    let workflows = [yaml(BUILD_DIST), yaml(".github/workflows/test.yml")];
    let (list, built, jobs) = (yaml("tests/environments.yaml"), build_script_targets(), test_jobs(&workflows));
    let problems = environment_problems(&list, &built, &jobs);
    println!("実際: テストを実行するジョブ={jobs:?}\n実際: 一覧との違い={problems:?}");
    assert!(problems.is_empty());

    // どれか 1 つでも欠ければ見つかる
    let changed = |from: &str, to: &str| {
        let text = repo_file("tests/environments.yaml");
        assert!(text.contains(from));
        environment_problems(&yaml_node::parse(&text.replacen(from, to, 1)).unwrap().unwrap(), &built, &jobs)
    };
    assert_eq!(changed("target: aarch64-apple-darwin", "target: x").len(), 3);
    assert_eq!(changed("check: test", "check: none").len(), 1);
    let no_reason = yaml_node::parse("environments:\n  - { target: x86_64-apple-darwin, check: build-only }\n").unwrap().unwrap();
    assert!(environment_problems(&no_reason, &built, &jobs)[0].contains("理由"));
    for i in 0..jobs.len() {
        let mut fewer = jobs.clone();
        fewer.remove(i);
        assert_eq!(environment_problems(&list, &built, &fewer).len(), 1);
    }
    let fewer: BTreeSet<String> = built.iter().skip(1).cloned().collect();
    assert_eq!(environment_problems(&list, &fewer, &jobs).len(), 1);
}

/// 0.9.19 が Linux で出した、案件 case の sdh check --format json の引数と標準出力。引数の <ROOT> は root に直す。
fn recorded_check(case: &str, root: &str) -> (Vec<String>, String) {
    let text = repo_file(&format!("conformance/testdata/baseline/outputs/{case}.txt"));
    let mut lines = text.lines().skip_while(|l| !(l.starts_with("$ sdh check") && l.contains("--format json") && !l.contains("--new-only")));
    let title = lines.next().unwrap_or_else(|| panic!("{case} の記録に sdh check --format json がありません"));
    let args = title.split(' ').skip(2).map(|a| a.replace("<ROOT>", root)).collect();
    let body = lines.take_while(|l| !l.starts_with("$ ")).filter_map(|l| l.strip_prefix("1|"));
    let mut out: String = body.map(|l| format!("{l}\n")).collect();
    if let Some(without_newline) = out.strip_suffix("\n\\\n") {
        out = without_newline.into();
    }
    (args, out.replace("<VERSION>", env!("CARGO_PKG_VERSION")))
}

/// JSON の値の中の文字列をすべて集める。
fn strings_in(v: &JsonValue) -> Vec<String> {
    match v {
        JsonValue::Str(s) => vec![s.clone()],
        JsonValue::Array(items) => items.iter().flat_map(strings_in).collect(),
        JsonValue::Object(items) => items.iter().flat_map(|(_, v)| strings_in(v)).collect(),
        _ => vec![],
    }
}

/// どの OS で実行しても、Linux での記録と同じバイト列になることを確認する。両方で合格すれば、Windows と Linux の出力も同じになる。
#[test]
fn ac_0024_29_paths() {
    let cases: Vec<String> = std::fs::read_dir(repo_root().join("conformance/testdata/cases")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    let recorded: Vec<&String> = cases.iter().filter(|c| repo_root().join(format!("conformance/testdata/baseline/outputs/{c}.txt")).is_file()).collect();
    println!("実際: 入力の数={}", recorded.len());
    assert_eq!(recorded.len(), 25);
    let (mut different, mut separators) = (vec![], vec![]);
    for case in recorded {
        let w = Workspace::from_case(case);
        let (args, expected) = recorded_check(case, &w.path().to_string_lossy());
        let out = w.sdh(&args.iter().map(String::as_str).collect::<Vec<_>>());
        if out.stdout != since_baseline::json(case, &expected) {
            different.push(case);
        }
        let report = json_read::parse(&out.stdout).ok();
        let places = ["findings", "unobserved"].into_iter().filter_map(|key| report.as_ref()?.get(key));
        let texts = places.flat_map(strings_in);
        separators.extend(texts.filter(|t| t.contains('\\')));
    }
    println!("実際: 記録と違う入力={different:?} \\ を含む位置={separators:?}");
    assert!(different.is_empty() && separators.is_empty());
}

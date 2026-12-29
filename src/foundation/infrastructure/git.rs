//! git コマンドの実行。git が無い・リポジトリでない・見つからないときは、Err・None・空を返す（POL-0104-GIT-OPTIONAL）。
//! ファイルのパスは、root（案件のフォルダー）からの `/` 区切りの相対パスで渡す。

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use super::temp_dir::TempDir;
use crate::foundation::domain::date::is_date;
use crate::foundation::domain::digest::{blob_id, lf};
use crate::foundation::domain::git::{prefix, under};

/// コマンドを実行し、標準出力を返す。失敗すれば、標準エラーの文を返す。
fn output(command: &mut Command) -> Result<Vec<u8>, String> {
    let out = command.output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(out.stdout) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

/// root で git を実行し、標準出力をバイト列のまま返す。
pub fn run_bytes(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    output(Command::new("git").arg("-C").arg(root).args(args))
}

/// root で git を実行し、標準出力を文字列で返す（最後の改行は除く）。
pub fn run(root: &Path, args: &[&str]) -> Result<String, String> {
    run_bytes(root, args).map(|out| String::from_utf8_lossy(&out).trim_end_matches('\n').to_string())
}

/// root で git を実行する関数。[`GitCommand`](crate::foundation::domain::git::GitCommand) を受け取る処理に渡す。
pub fn runner(root: &Path) -> impl Fn(&[&str]) -> Result<String, String> + '_ {
    move |args| run(root, args)
}

/// 出力の 1 行を返す。失敗すれば空。
fn line(root: &Path, args: &[&str]) -> String {
    run(root, args).unwrap_or_default().trim().to_string()
}

/// git に設定した、作業する人のメールアドレス。無ければ空。
pub fn user_email(root: &Path) -> String {
    line(root, &["config", "user.email"])
}

/// 今のコミットの ID。無ければ空。
pub fn head(root: &Path) -> String {
    line(root, &["rev-parse", "HEAD"])
}

/// コミット・ブランチ・タグの名前を、コミットの ID にする。
pub fn commit_id(root: &Path, reference: &str) -> Result<String, String> {
    run(root, &["rev-parse", "--verify", &format!("{reference}^{{commit}}")]).map(|s| s.trim().to_string())
}

/// 履歴が途中までしか無いリポジトリ（浅い clone）か。
pub fn is_shallow(root: &Path) -> bool {
    line(root, &["rev-parse", "--is-shallow-repository"]) == "true"
}

/// ファイルを最後に変えたコミットの、作者のメールアドレス。コミットしていなければ空。
pub fn last_author(root: &Path, file: &str) -> String {
    line(root, &["log", "-1", "--format=%ae", "--", file])
}

/// ファイルを初めてコミットした日（`YYYY-MM-DD`）。コミットしていなければ None。
pub fn first_commit_date(root: &Path, file: &str) -> Option<String> {
    let out = run(root, &["log", "--diff-filter=A", "--format=%ad", "--date=short", "--", file]).ok()?;
    out.lines().last().filter(|d| is_date(d)).map(str::to_string)
}

/// ファイル（フォルダーなら、その中のファイル）に、コミットしていない変更があるか。
pub fn is_dirty(root: &Path, file: &str) -> bool {
    !line(root, &["status", "--porcelain", "--", file]).is_empty()
}

/// コミットしていない変更のあるファイル。新しいファイルを含み、.gitignore で外したものは含まない。
/// 名前を変えたものは、新しい名前と元の名前の両方を返す。root の外のものは「（リポジトリの）<最上位からのパス>」と書く。
pub fn uncommitted(root: &Path) -> Vec<String> {
    // -z：日本語のパスを、引用符で囲まずに受け取る。all：新しいフォルダーの中を、ファイルごとに受け取る
    let status = run(root, &["status", "--porcelain", "-z", "--untracked-files=all"]).unwrap_or_default();
    let prefix = prefix(&runner(root));
    let shown = |p: &str| under(&prefix, p).map_or_else(|| format!("（リポジトリの）{p}"), str::to_string);
    let mut out = vec![];
    let mut items = status.split('\0').filter(|x| !x.is_empty());
    // 1 件は「XY パス」の形。名前を変えたもの（R・C）だけは、次の項目に元の名前が続く
    while let Some(item) = items.next() {
        out.push(shown(item.get(3..).unwrap_or("")));
        if item.get(..2).is_some_and(|code| code.contains(['R', 'C'])) {
            out.extend(items.next().map(shown));
        }
    }
    out
}

/// ブロブ ID から、中身を文字列で取り出す（最後の改行は除く）。無ければ None。
pub fn blob_text(root: &Path, blob: &str) -> Option<String> {
    run(root, &["cat-file", "-p", blob]).ok()
}

/// コミット（`HEAD` も可）の時点のファイルの中身を、バイト列のまま返す。その時点に無ければ Ok(None)。
pub fn file_at(root: &Path, commit: &str, file: &str) -> Result<Option<Vec<u8>>, String> {
    let object = at(commit, file);
    let exists = Command::new("git").arg("-C").arg(root).args(["cat-file", "-e", &object]).output().map_err(|e| e.to_string())?;
    if !exists.status.success() {
        return Ok(None);
    }
    run_bytes(root, &["cat-file", "-p", &object]).map(Some)
}

/// コミットの中のファイルの書き方。`./` を付けると、最上位ではなく root からのパスになる。
fn at(commit: &str, file: &str) -> String {
    format!("{commit}:./{file}")
}

/// ファイルの中身 content が、最後のコミットの中身と同じか。改行を直した値と直さない値の、どちらかが合えばよい。
pub fn same_as_head(root: &Path, file: &str, content: &[u8]) -> bool {
    same_as(root, "HEAD", file, content)
}

/// ファイルの中身 content が、tree（コミットか AUTO_MERGE）の中身と同じか。比べ方は [`is_blob`]。
pub fn same_as(root: &Path, tree: &str, file: &str, content: &[u8]) -> bool {
    blob_at(root, tree, file).is_some_and(|blob| is_blob(root, content, &blob))
}

/// 中身が、ブロブ ID のものと同じか。改行を直した値と直さない値の、どちらかが合えばよい。
pub fn is_blob(root: &Path, content: &[u8], blob: &str) -> bool {
    blob_id(content) == blob || file_blob_id(root, content) == blob
}

/// tree の中のファイルのブロブ ID。無ければ None。
pub fn blob_at(root: &Path, tree: &str, file: &str) -> Option<String> {
    run(root, &["rev-parse", "--verify", "--quiet", &at(tree, file)]).ok().map(|id| id.trim().to_string())
}

/// コミットの、フォルダー folder の中のファイルとブロブ ID。
pub fn blobs_under(root: &Path, commit: &str, folder: &str) -> Result<BTreeMap<String, String>, String> {
    let listed = run(root, &["ls-tree", "-r", "-z", commit, "--", folder])?;
    // 1 件は「モード 種類 ID<タブ>パス」の形
    let one = |item: &str| item.split_once('\t').and_then(|(info, path)| Some((path.to_string(), info.split(' ').nth(2)?.to_string())));
    Ok(listed.split('\0').filter_map(one).collect())
}

/// マージの相手のコミット（MERGE_HEAD の行）。マージの途中でなければ空。
fn merge_heads(root: &Path) -> Vec<String> {
    let path = line(root, &["rev-parse", "--git-path", "MERGE_HEAD"]);
    let text = if path.is_empty() { String::new() } else { std::fs::read_to_string(root.join(path)).unwrap_or_default() };
    text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect()
}

/// git のマージの途中か。相手のコミットの数によらない。
pub fn is_merging(root: &Path) -> bool {
    !merge_heads(root).is_empty()
}

/// 途中のマージ。自分の側は HEAD。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeInProgress {
    pub theirs: String,
    /// 分かれる前のコミット。共通の履歴が無ければ None
    pub base: Option<String>,
}

/// 相手のコミットが 1 つのマージの途中なら、その相手と分かれる前のコミット。
pub fn merge_in_progress(root: &Path) -> Option<MergeInProgress> {
    let [theirs] = <[String; 1]>::try_from(merge_heads(root)).ok()?;
    let base = line(root, &["merge-base", "HEAD", &theirs]);
    Some(MergeInProgress { theirs, base: Some(base).filter(|base| !base.is_empty()) })
}

/// マージで衝突したファイル。option が `-u` なら衝突したままのもの、`--resolve-undo` なら直したもの。
fn conflicts(root: &Path, option: &str) -> BTreeSet<String> {
    let listed = run(root, &["ls-files", option, "-z"]).unwrap_or_default();
    listed.split('\0').filter_map(|item| item.split_once('\t')).map(|(_, path)| path.to_string()).collect()
}

/// 衝突したままのファイル。
pub fn unmerged_files(root: &Path) -> BTreeSet<String> {
    conflicts(root, "-u")
}

/// 衝突を直して、インデックスに入れたファイル。
pub fn resolved_files(root: &Path) -> BTreeSet<String> {
    conflicts(root, "--resolve-undo")
}

/// 案件のファイルの中身から求めるブロブ ID。
/// git が改行を直して入れる設定（[`converts_newlines`]）なら、CRLF を LF にしてから計算し、git の中と同じ値にする。
pub fn file_blob_id(root: &Path, content: &[u8]) -> String {
    if converts_newlines(root) { blob_id(&lf(content)) } else { blob_id(content) }
}

/// git が CRLF を LF に直してから入れる設定（core.autocrlf が true か input）か。
/// 実行中に設定は変わらないとみなし、root ごとに 1 回だけ git から読む。
pub fn converts_newlines(root: &Path) -> bool {
    static KNOWN: Mutex<BTreeMap<PathBuf, bool>> = Mutex::new(BTreeMap::new());
    let known = |f: &mut dyn FnMut(&mut BTreeMap<PathBuf, bool>)| f(&mut KNOWN.lock().unwrap_or_else(|e| e.into_inner()));
    let mut found = None;
    known(&mut |m| found = m.get(root).copied());
    found.unwrap_or_else(|| {
        let v = matches!(line(root, &["config", "core.autocrlf"]).as_str(), "true" | "input");
        known(&mut |m| {
            m.insert(root.to_path_buf(), v);
        });
        v
    })
}

/// [`export_tree`] の誤り。どちらの文も、呼び出し元が利用者に示す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// git が失敗した（コミットが無い、リポジトリでないなど）。
    Git(String),
    /// 一時フォルダーを作れないなど、git の外の失敗。
    Other(String),
}

/// コミット・ブランチ・タグの時点のファイルを、すべて一時フォルダーに取り出す。
/// root がリポジトリの途中のフォルダーなら、そのフォルダーの中だけを取り出す。作業中のファイルとインデックスは変えない。
/// git archive を使わないのは、.gitattributes の export-ignore を付けたファイルが抜けるため。
pub fn export_tree(root: &Path, reference: &str) -> Result<TempDir, ExportError> {
    let tree = run(root, &["rev-parse", "--verify", &at(reference, "")]).map_err(ExportError::Git)?;
    let git_dir = run(root, &["rev-parse", "--absolute-git-dir"]).map_err(ExportError::Git)?;
    let temp = |name: &str| TempDir::new(name).map_err(|e| ExportError::Other(e.to_string()));
    let (files, work) = (temp("sdh-base-")?, temp("sdh-index-")?);
    let index = work.path().join("index");
    let envs: [(&str, &OsStr); 3] =
        [("GIT_DIR", git_dir.trim().as_ref()), ("GIT_WORK_TREE", files.path().as_ref()), ("GIT_INDEX_FILE", index.as_ref())];
    for args in [&["read-tree", "--no-sparse-checkout", tree.trim()][..], &["checkout-index", "--all", "--force", "--quiet"]] {
        output(Command::new("git").current_dir(files.path()).envs(envs).args(args)).map_err(ExportError::Git)?;
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::super::files::write;
    use super::*;

    /// 案件のフォルダー proj を途中に持つリポジトリ。
    fn repository() -> (TempDir, PathBuf) {
        let d = TempDir::new("sdh-git-").unwrap();
        let root = d.path().join("proj");
        write(&root.join("a.txt"), "one\n").unwrap();
        write(&root.join("日本.txt"), "two\n").unwrap();
        write(&d.path().join("outside.txt"), "x\n").unwrap();
        write(&d.path().join(".gitattributes"), "a.txt export-ignore\n").unwrap();
        git(&root, &["init", "-q", ".."]);
        for (k, v) in [("user.email", "a@example.invalid"), ("user.name", "a"), ("commit.gpgsign", "false"), ("core.autocrlf", "false")] {
            git(&root, &["config", k, v]);
        }
        git(&root, &["add", "-A", ".."]);
        git(&root, &["commit", "-qm", "1"]);
        (d, root)
    }

    fn git(root: &Path, args: &[&str]) {
        run(root, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"));
    }

    #[test]
    fn reads_history_from_a_subfolder() {
        let (_d, root) = repository();
        assert_eq!((user_email(&root).as_str(), last_author(&root, "a.txt").as_str()), ("a@example.invalid", "a@example.invalid"));
        assert_eq!(commit_id(&root, "HEAD"), Ok(head(&root)));
        assert!(first_commit_date(&root, "a.txt").is_some() && !is_shallow(&root));
        assert_eq!(file_at(&root, "HEAD", "a.txt"), Ok(Some(b"one\n".to_vec())));
        assert_eq!(file_at(&root, "HEAD", "none"), Ok(None));
        assert_eq!(blob_text(&root, &blob_id(b"one\n")).as_deref(), Some("one"));
        assert!(same_as_head(&root, "a.txt", b"one\n") && !same_as_head(&root, "a.txt", b"one\r\n"));
    }

    #[test]
    fn lists_uncommitted_files() {
        let (d, root) = repository();
        assert!(uncommitted(&root).is_empty() && !is_dirty(&root, "a.txt"));
        git(&root, &["mv", "日本.txt", "新.txt"]);
        write(&root.join("n/new.txt"), "n").unwrap();
        write(&d.path().join("outside.txt"), "y\n").unwrap();
        let mut got = uncommitted(&root);
        got.sort();
        assert_eq!(got, ["n/new.txt", "新.txt", "日本.txt", "（リポジトリの）outside.txt"]);
        assert!(is_dirty(&root, "n"));
    }

    #[test]
    fn reads_a_merge_from_a_subfolder() {
        let (_d, root) = repository();
        let commit = |text: &str| {
            write(&root.join("a.txt"), text).unwrap();
            git(&root, &["commit", "-qam", text]);
        };
        git(&root, &["branch", "-M", "main"]);
        let base = head(&root);
        git(&root, &["checkout", "-qb", "other"]);
        commit("theirs\n");
        let theirs = head(&root);
        git(&root, &["checkout", "-q", "main"]);
        commit("ours\n");
        assert!(merge_in_progress(&root).is_none());
        assert!(run(&root, &["merge", "--no-commit", "--no-ff", "other"]).is_err());
        let merge = merge_in_progress(&root).unwrap();
        assert_eq!((merge.theirs, merge.base), (theirs, Some(base)));
        assert!(unmerged_files(&root).into_iter().eq(["a.txt"]) && resolved_files(&root).is_empty());
        assert_eq!(blobs_under(&root, "other", ".").unwrap().get("a.txt"), Some(&blob_id(b"theirs\n")));
        assert!(same_as(&root, "other", "a.txt", b"theirs\n") && !same_as(&root, "HEAD", "a.txt", b"theirs\n"));
        git(&root, &["add", "a.txt"]);
        assert!(unmerged_files(&root).is_empty() && resolved_files(&root).into_iter().eq(["a.txt"]));
    }

    #[test]
    fn exports_the_folder_without_touching_the_work_tree() {
        let (_d, root) = repository();
        write(&root.join("a.txt"), "changed\n").unwrap();
        let out = export_tree(&root, "HEAD").unwrap();
        assert_eq!(super::super::files::walk(out.path(), &|_| false), ["a.txt", "日本.txt"]);
        assert_eq!(std::fs::read(out.path().join("a.txt")).unwrap(), b"one\n");
        assert_eq!(uncommitted(&root), ["a.txt"]);
        assert!(matches!(export_tree(&root, "none"), Err(ExportError::Git(_))));
    }

    #[test]
    fn newline_setting_decides_the_blob_id() {
        let (_a, plain) = repository();
        let (_b, converting) = repository();
        git(&converting, &["config", "core.autocrlf", "input"]);
        assert_eq!(file_blob_id(&plain, b"x\r\n"), blob_id(b"x\r\n"));
        assert_eq!(file_blob_id(&converting, b"x\r\n"), blob_id(b"x\n"));
        assert_eq!(file_blob_id(&converting, b"\0\r\n"), blob_id(b"\0\r\n"));
    }

    #[test]
    fn outside_a_repository_nothing_panics() {
        let d = TempDir::new("sdh-nogit-").unwrap();
        let root = d.path();
        assert!(run(root, &["status"]).is_err() && commit_id(root, "HEAD").is_err());
        assert_eq!((head(root), last_author(root, "a")), (String::new(), String::new()));
        assert!(uncommitted(root).is_empty() && !is_dirty(root, "a") && !same_as_head(root, "a", b""));
        assert_eq!(file_at(root, "HEAD", "a"), Ok(None));
        assert_eq!(file_blob_id(root, b""), blob_id(b""));
    }
}

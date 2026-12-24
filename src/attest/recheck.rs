//! CI での受領証の照合（sdh recheck）に使う処理。

use std::collections::BTreeMap;
use std::path::Path;

use sha2::{Digest, Sha256};

use super::{DIR, Receipt, cargo_test, go_test_json};
use crate::gojson;
use crate::util::join;

/// コミットの受領証を読む。
pub fn load_receipt(root: &Path, commit: &str) -> Result<Receipt, String> {
    let b = std::fs::read(join(root, &format!("{DIR}/{commit}.json"))).map_err(|e| e.to_string())?;
    let v = gojson::parse(&String::from_utf8_lossy(&b)).map_err(|e| format!("受領証を読めません: {e}"))?;
    Receipt::from_json(&v).map_err(|e| format!("受領証を読めません: {e}"))
}

/// 受領証のテストから、決まった種で一部を選ぶ。種はコミットの ID から作るので、同じコミットなら同じ組が選ばれる。
/// 全部を CI で流せない規模でも、手元の結果の偽りを見つけられるようにするため（04）。
pub fn pick(tests: &[String], commit: &str, n: usize) -> Vec<String> {
    let mut sorted = tests.to_vec();
    sorted.sort();
    if n >= sorted.len() {
        return sorted;
    }
    let mut ss: Vec<(u64, String)> = sorted
        .into_iter()
        .map(|t| {
            let h = Sha256::digest(format!("{commit}\0{t}").as_bytes());
            (u64::from_be_bytes(h[..8].try_into().unwrap()), t)
        })
        .collect();
    ss.sort_by_key(|x| x.0);
    let mut out: Vec<String> = ss.into_iter().take(n).map(|x| x.1).collect();
    out.sort();
    out
}

/// Go の regexp.QuoteMeta。
fn quote_meta(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if "\\.+*?()|[]{}^$".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// コマンドが cargo test なら、test の位置を返す（cargo +toolchain test にも対応する）。
fn cargo_test_at(command: &[String]) -> Option<usize> {
    if command.first().map(String::as_str) != Some("cargo") {
        return None;
    }
    let i = if command.get(1).is_some_and(|a| a.starts_with('+')) { 2 } else { 1 };
    (command.get(i).map(String::as_str) == Some("test")).then_some(i)
}

/// テストのコマンドに、選んだテストだけを流す指定を足す。
///   - go test：-run '^(A|B)$' を足し（元の -run は外す）、-json が無ければ足す
///   - cargo test：-- の後に --exact と、選んだテストのパスを足す（元の --skip・--exact は外す）
///
/// どちらでもなければ None。
pub fn run_filter(command: &[String], tests: &[String]) -> Option<Vec<String>> {
    if let Some(i) = cargo_test_at(command) {
        let mut out: Vec<String> = command[..=i].to_vec();
        let rest = &command[i + 1..];
        let sep = rest.iter().position(|a| a == "--");
        let (cargo_args, lib_args) = match sep {
            Some(p) => (&rest[..p], &rest[p + 1..]),
            None => (rest, &rest[rest.len()..]),
        };
        out.extend(cargo_args.iter().cloned());
        out.push("--".into());
        let mut skip = false;
        for a in lib_args {
            if skip {
                skip = false;
                continue;
            }
            if a == "--skip" {
                skip = true;
                continue;
            }
            if a.starts_with("--skip=") || a == "--exact" {
                continue;
            }
            out.push(a.clone());
        }
        out.push("--exact".into());
        out.extend(tests.iter().cloned());
        return Some(out);
    }
    if command.len() < 2 || command[0] != "go" || command[1] != "test" {
        return None;
    }
    // 「パッケージ#名前」（同じ名前のテストが複数のパッケージにあるとき）は、-run には名前だけを渡す
    let names: std::collections::BTreeSet<&str> = tests.iter().map(|t| t.rsplit_once('#').map_or(t.as_str(), |(_, n)| n)).collect();
    let quoted: Vec<String> = names.into_iter().map(quote_meta).collect();
    let mut out: Vec<String> = vec!["go".into(), "test".into()];
    let mut skip = false;
    for a in &command[2..] {
        if skip {
            skip = false;
            continue;
        }
        if a == "-run" {
            skip = true; // 元の -run は外す
            continue;
        }
        if a.starts_with("-run=") {
            continue;
        }
        out.push(a.clone());
    }
    // -run はパッケージの指定より前に置く
    let pkg_start = (2..out.len()).find(|&i| !out[i].starts_with('-')).unwrap_or(out.len());
    let mut filtered: Vec<String> = out[..pkg_start].to_vec();
    filtered.push("-run".into());
    filtered.push(format!("^({})$", quoted.join("|")));
    filtered.extend(out[pkg_start..].iter().cloned());
    if !filtered.iter().any(|a| a == "-json") {
        filtered.insert(2, "-json".into());
    }
    Some(filtered)
}

/// 受領証のテストのうち、コマンドを再実行すれば結果が出るもの。go test・cargo test に JUnit の XML を合わせた受領証には、
/// ほかの言語のテスト（「クラス名#テスト名」）も入っているので除く（再実行の出力に出ないので、合わないことになってしまう）。
pub fn rerunnable(command: &[String], test: &str) -> bool {
    match test.rsplit_once('#') {
        None => true,
        Some((pkg, name)) => cargo_test_at(command).is_none() && !pkg.contains(' ') && ["Test", "Example", "Fuzz"].iter().any(|p| name.starts_with(p)),
    }
}

/// 再実行の出力から、テストごとの結果を読む（cargo test なら cargo test の出力、それ以外は go test -json）。
pub fn rerun_results(command: &[String], out: &[u8]) -> BTreeMap<String, String> {
    if cargo_test_at(command).is_some() { cargo_test(out) } else { go_test_json(out) }
}

/// 検証の後には、AI レビュー・合議・デモなどのコミットが続くので、少ない数で打ち切らない。
const SEARCH_COMMITS: usize = 20;

/// 今のコミットの受領証を探す。受領証をコミットするとコミットの ID が変わるので、
/// 今のコミットに無ければ、テストの結果を変えないファイル（record_path）しか変えていないコミットをさかのぼって探す（最大 SEARCH_COMMITS）。
/// マージコミットは、親ごとに比べる。どの親とも、ほかのファイルに差があれば、テストした中身と違うので引き継がない。
/// 戻り値は、受領証と、受領証のコミット。
pub fn find_receipt(root: &Path, git: &dyn Fn(&[&str]) -> Result<String, String>) -> Result<(Receipt, String), String> {
    const NONE: &str = "今のコミットのテストの受領証が無い（sdh attest で作り、コミットする）";
    let head = git(&["rev-parse", "HEAD"]).unwrap_or_default().trim().to_string();
    if head.is_empty() {
        return Err("git のコミットが無い".into());
    }
    // 近いコミットから順に見る。マージコミットは親が 2 つ以上あるので、中身を引き継いだ親（差が record_path だけの親）をすべてたどる
    let pre = crate::gitx::prefix(git);
    let mut queue = vec![head];
    let mut at = 0;
    while at < queue.len() && at < SEARCH_COMMITS {
        let commit = queue[at].clone();
        at += 1;
        if let Ok(r) = load_receipt(root, &commit) {
            return Ok((r, commit));
        }
        let parents = git(&["rev-parse", &format!("{commit}^@")]).unwrap_or_default();
        for parent in parents.split_whitespace() {
            if queue.iter().any(|c| c == parent) {
                continue;
            }
            // -z：日本語のパスも引用符で囲まずに受け取る。--no-renames：コードを記録の場所へ移したとき、消えた元のパスも受け取る
            let Ok(changed) = git(&["diff", "--name-only", "--no-renames", "-z", parent, &commit]) else { continue };
            if changed.split('\0').all(|f| f.is_empty() || crate::gitx::under(&pre, f).is_some_and(record_path)) {
                queue.push(parent.to_string());
            }
        }
    }
    Err(NONE.into())
}

/// いちばん新しい受領証（日時で比べる）。今のコミットのものとは限らないので、見せるためだけに使う。
pub fn latest_receipt(root: &Path) -> Option<Receipt> {
    crate::util::glob(root, &format!("{DIR}/*.json"))
        .into_iter()
        .filter_map(|f| load_receipt(root, crate::util::base(&f).trim_end_matches(".json")).ok())
        .max_by(|a, b| a.at.cmp(&b.at))
}

/// テストの結果を変えないファイル（受領証・審査・承認・AI レビュー・要判断事項の対処・委任・合議の記録と、sdh explain の置き場所・デモ）。
/// これだけを変えたコミットなら、前のコミットの受領証を使ってよい。
pub fn record_path(f: &str) -> bool {
    f.starts_with(&format!("{DIR}/"))
        || f.starts_with("spec/approvals/")
        || f.starts_with("spec/examinations/")
        || f.starts_with("spec/reviews/")
        || f.starts_with("spec/resolutions/")
        || f.starts_with(".sdh/explain/")
        || f == "spec/acceptances.yaml"
        || f == "spec/restarts.yaml"
        || f == "spec/delegations.yaml"
        || f.starts_with("spec/panels/")
        || demo_path(f)
}

/// sdh demo の台本・HTML・画像・音声か。demo/ にはプログラム（画面の写しを作るコードなど）も置けるので、フォルダーごとではなく、
/// デモの種類で決まる名前の台本と HTML（demo/ の直下）、demo/assets/ の画像、demo/audio/ の MP3（既定では git に入れないが、入れている案件もある）だけにする。
fn demo_path(f: &str) -> bool {
    let Some(rel) = f.strip_prefix("demo/") else { return false };
    if let Some(asset) = rel.strip_prefix("assets/") {
        let ext = asset.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        return ["png", "jpg", "jpeg", "gif", "webp", "svg"].contains(&ext.as_str());
    }
    if rel == ".gitignore" || (rel.starts_with("audio/") && rel.ends_with(".mp3")) {
        return true;
    }
    let Some(name) = rel.strip_suffix(".yaml").or_else(|| rel.strip_suffix(".html")) else { return false };
    !name.contains('/') && (name == "product" || name == "full" || name.starts_with("story-") || name.starts_with("change-"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn filters() {
        assert_eq!(
            run_filter(&v(&["go", "test", "-count=1", "-run", "X", "./...", "-v"]), &v(&["TestA", "TestB.x"])).unwrap(),
            v(&["go", "test", "-json", "-count=1", "-run", "^(TestA|TestB\\.x)$", "./...", "-v"])
        );
        assert_eq!(run_filter(&v(&["go", "test", "-json"]), &v(&["T"])).unwrap(), v(&["go", "test", "-json", "-run", "^(T)$"]));
        assert_eq!(
            run_filter(&v(&["cargo", "test", "--workspace", "--", "--skip", "slow", "--test-threads=2"]), &v(&["tests::a", "b"])).unwrap(),
            v(&["cargo", "test", "--workspace", "--", "--test-threads=2", "--exact", "tests::a", "b"])
        );
        assert_eq!(run_filter(&v(&["cargo", "+nightly", "test"]), &v(&["a"])).unwrap(), v(&["cargo", "+nightly", "test", "--", "--exact", "a"]));
        assert_eq!(run_filter(&v(&["go", "test", "-json"]), &v(&["ex.com/a#TestX", "ex.com/b#TestX"])).unwrap(), v(&["go", "test", "-json", "-run", "^(TestX)$"]));
        // JUnit の XML から読んだテストは、go test・cargo test の再実行では出てこない
        let go = v(&["go", "test"]);
        assert!(rerunnable(&go, "TestX") && rerunnable(&go, "ex.com/a#TestX") && !rerunnable(&go, "Pay approves#Pay approves"));
        assert!(rerunnable(&v(&["cargo", "test"]), "tests::a") && !rerunnable(&v(&["cargo", "test"]), "com.shop.OrderTest#x"));
        assert!(run_filter(&v(&["mvn", "test"]), &v(&["a"])).is_none());
        assert!(run_filter(&v(&["cargo", "build"]), &v(&["a"])).is_none());
    }

    #[test]
    fn picks_stably() {
        let names = v(&["a", "b", "c", "d", "e"]);
        let p = pick(&names, "abc", 2);
        assert_eq!(p.len(), 2);
        assert_eq!(p, pick(&names, "abc", 2));
        assert_eq!(pick(&names, "abc", 10), names);
    }

    // 合議・委任の記録とデモは、テストの結果を変えない。demo/ に置いたプログラムや、ほかの仕様は変えうる。
    #[test]
    fn record_paths() {
        for f in [
            ".sdh/attest/c1.json",
            "spec/approvals/verify.yaml",
            "spec/panels/verify.yaml",
            "spec/delegations.yaml",
            "demo/product.yaml",
            "demo/product.html",
            "demo/story-STORY-0001-initial.html",
            "demo/change-CHG-0001.yaml",
            "demo/.gitignore",
            "demo/audio/product/0fc8.mp3",
            "demo/assets/initial/STORY-0001/画面.PNG",
        ] {
            assert!(record_path(f), "{f} は、受領証を引き継いでよい");
        }
        for f in ["demo/scenes/main.go", "demo/assets/gen.go", "demo/assets/data.yaml", "demo/index.html", "demo/story-x/main.yaml", "demo/story-x.go", "spec/panels.go", "spec/features/FEAT-0001.yaml", "src/a.go"] {
            assert!(!record_path(f), "{f} が変わったら、受領証を引き継がない");
        }
    }

    #[test]
    fn finds_receipt_through_record_commits() {
        let root = std::env::temp_dir().join(format!("sdh-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let rc = Receipt { commit: "c1".into(), format: "sdh/attest@1".into(), ..Default::default() };
        super::super::save(&root, &rc).unwrap();
        let git = |args: &[&str]| -> Result<String, String> {
            match args {
                ["rev-parse", "HEAD"] => Ok("c3\n".into()),
                ["diff", "--name-only", "--no-renames", "-z", "c2", "c3"] => Ok("spec/approvals/verify.yaml\0spec/panels/verify.yaml\0".into()),
                ["rev-parse", "c3^@"] => Ok("c2".into()),
                ["diff", "--name-only", "--no-renames", "-z", "c1", "c2"] => Ok(".sdh/attest/c1.json".into()),
                ["rev-parse", "c2^@"] => Ok("c1".into()),
                _ => Err("x".into()),
            }
        };
        let (r, c) = find_receipt(&root, &git).unwrap();
        assert_eq!((r.commit.as_str(), c.as_str()), ("c1", "c1"));
        let git2 = |args: &[&str]| -> Result<String, String> {
            match args {
                ["rev-parse", "HEAD"] => Ok("c3".into()),
                ["rev-parse", "c3^@"] => Ok("c1".into()),
                ["diff", ..] => Ok("src/a.go".into()),
                _ => Err("x".into()),
            }
        };
        assert_eq!(find_receipt(&root, &git2).unwrap_err(), "今のコミットのテストの受領証が無い（sdh attest で作り、コミットする）");
        let _ = std::fs::remove_dir_all(&root);
    }
}

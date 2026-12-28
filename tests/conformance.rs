//! 適合テスト：conformance/testdata/cases/<例>/input を、ビルドした sdh で検査した結果が、<例>/expected.json と一致するかを確かめる（04 の「適合テスト」）。
//! sdh check の JSON には sdh のバージョンが入らないので、バージョンが上がっても、期待する結果はそのままバイト単位で比べる。
//!
//! 0.9.19 の時点の 25 の例は書き直さない（tests/acceptance/feat_0024_baseline.rs が、変わっていないことを確かめる）。
//! 例を足すときは、input を置いて SDH_UPDATE=1 cargo test --test conformance を実行すると、まだ無い expected.json だけを作る。中身は人が確かめる。

use std::path::{Path, PathBuf};
use std::process::Command;

#[allow(dead_code)]
#[path = "acceptance/support/since_baseline.rs"]
mod since_baseline;

fn cases() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance/testdata/cases");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir).expect("例がありません").filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    out.sort();
    assert!(!out.is_empty(), "例がありません");
    out
}

/// 終わったら消す一時フォルダー。
struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().map(|e| e.unwrap()) {
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

/// 例の入力を、git のリポジトリでない一時フォルダーに置く。このリポジトリの履歴が結果に入らないようにするため。
fn input(dir: &Path, test: &str) -> Temp {
    let t = Temp(std::env::temp_dir().join(format!("sdh-conformance-{}-{test}-{}", std::process::id(), dir.file_name().unwrap().to_str().unwrap())));
    copy(&dir.join("input"), &t.0);
    t
}

/// 例に today（今日の日付を 1 行で書いたファイル）があれば、--today で渡す。
/// 受容の見直しの期限を、テストを実行する日に関係なく確かめるため。
fn run(dir: &Path, root: &Temp) -> String {
    let mut c = Command::new(env!("CARGO_BIN_EXE_sdh"));
    c.args(["check", "--format", "json", "--root"]).arg(&root.0);
    if let Ok(t) = std::fs::read_to_string(dir.join("today")) {
        c.args(["--today", t.trim()]);
    }
    let o = c.output().expect("sdh を起動できません");
    assert!(!o.stdout.is_empty(), "{}: 検査できません（{}）\n{}", dir.display(), o.status, String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).expect("UTF-8 の出力")
}

#[test]
fn cases_match_expected() {
    let update = std::env::var("SDH_UPDATE").is_ok_and(|v| v == "1");
    let mut failed = vec![];
    for dir in cases() {
        let got = run(&dir, &input(&dir, "expected"));
        let want = dir.join("expected.json");
        if update && !want.exists() {
            std::fs::write(&want, &got).unwrap();
            continue;
        }
        let b = std::fs::read_to_string(&want).unwrap().replace("\r\n", "\n");
        let b = since_baseline::json(dir.file_name().unwrap().to_str().unwrap(), &b);
        if b != got {
            failed.push(format!("{}\n--- 期待\n{b}\n--- 結果\n{got}", dir.display()));
        }
    }
    assert!(failed.is_empty(), "結果が期待と違います:\n{}", failed.join("\n\n"));
}

/// 同じ入力なら同じ結果になることを確かめる（01 の P4）。
#[test]
fn deterministic() {
    for dir in cases() {
        let root = input(&dir, "deterministic");
        let first = run(&dir, &root);
        for _ in 0..4 {
            assert_eq!(first, run(&dir, &root), "{}: 実行ごとに結果が変わります", dir.display());
        }
    }
}

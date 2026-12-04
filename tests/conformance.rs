//! 適合テスト：conformance/testdata/cases/<例>/input を検査した結果が、<例>/expected.json と一致するかを確かめる（04 の「適合テスト」）。
//! 判定を変えたときは、SDH_UPDATE=1 cargo test --test conformance で期待する結果を書き直し、差分を人が確かめる。

use std::path::{Path, PathBuf};

/// 適合テストで使う sdh コマンドの版。版が上がっても期待する結果が変わらないように固定する。
const TOOL_VERSION: &str = "0.1.0";

fn cases() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance/testdata/cases");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir).expect("例がありません").filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    out.sort();
    assert!(!out.is_empty(), "例がありません");
    out
}

/// 例に today（今日の日付を 1 行で書いたファイル）があれば、sdh check --today と同じく、入力として渡す。
/// 受容の見直しの期限を、テストを実行する日に関係なく確かめるため。
fn run(dir: &Path) -> String {
    let today = std::fs::read_to_string(dir.join("today")).ok().map(|t| t.trim().to_string());
    let r = sdh::check::run_on(&dir.join("input"), TOOL_VERSION, today.as_deref()).expect("検査できません");
    sdh::report::to_json(&r)
}

#[test]
fn cases_match_expected() {
    let update = std::env::var("SDH_UPDATE").is_ok_and(|v| v == "1");
    let mut failed = vec![];
    for dir in cases() {
        let got = run(&dir);
        let want = dir.join("expected.json");
        if update {
            std::fs::write(&want, &got).unwrap();
            continue;
        }
        let b = std::fs::read_to_string(&want).unwrap().replace("\r\n", "\n");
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
        let first = run(&dir);
        for _ in 0..4 {
            assert_eq!(first, run(&dir), "{}: 実行ごとに結果が変わります", dir.display());
        }
    }
}

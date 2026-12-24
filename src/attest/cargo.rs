//! cargo test（Rust の libtest）の素の出力を読む。
//!
//! 読む行は「test <パス> ... ok」「... FAILED」「... ignored」「... ignored, <理由>」だけ。
//! 複数のテストのバイナリ（単体・tests/ の結合テスト）の出力が続いていても、行ごとに読むので、まとめて読める。
//! 同じパスが複数のバイナリにあるときは、1 つでも落ちていれば fail、落ちずに実行しないものがあれば skip。
//! ドキュメントのテスト（test src/lib.rs - f (line 3) ... ok）は、行の番号で名前が変わり、受入基準にも結び付かないので読まない。
//! --nocapture で、テストの出力が「test x ... 」と結果の間に挟まった行も読まない（並列の実行では、結果は 1 行で出る）。

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

static RE_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^test (\S.*?)(?: - should panic(?: with .*)?)? \.\.\. (ok|FAILED|ignored(?:, .*)?)$").unwrap());
static RE_DOCTEST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r" - .* \(line [0-9]+\)( - compile( fail)?)?$|\(line [0-9]+\)$").unwrap());

/// cargo test の出力から、テストのパス（tests::ac_0001_01_rounds など）ごとの結果（pass / fail / skip）を読む。
pub fn cargo_test(out: &[u8]) -> BTreeMap<String, String> {
    let mut res: BTreeMap<String, String> = BTreeMap::new();
    for line in String::from_utf8_lossy(out).lines() {
        let line = line.trim_end();
        let Some(c) = RE_LINE.captures(line) else { continue };
        let name = c[1].to_string();
        if RE_DOCTEST.is_match(&name) {
            continue;
        }
        let st = match &c[2] {
            "ok" => "pass",
            "FAILED" => "fail",
            _ => "skip",
        };
        let st = super::worse(res.get(&name).map_or(st, String::as_str), st).to_string();
        res.insert(name, st);
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attest::{TestRef, results};

    #[test]
    fn reads_libtest_output() {
        let out = b"
running 4 tests
test tests::ac_0001_01_rounds ... ok
test pricing::tests::ac_0001_02_floor ... FAILED
test tests::slow ... ignored, takes long
test tests::panics - should panic ... ok
test bench_x ... bench:  1 ns/iter (+/- 0)

test result: FAILED. 2 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/it.rs (target/debug/deps/it-abc)

running 2 tests
test ac_0001_03_end_to_end ... ok\r
test tests::ac_0001_01_rounds ... FAILED

   Doc-tests sdh

running 1 test
test src/lib.rs - f (line 3) ... ok
test src/lib.rs - g (line 9) - compile fail ... ok
";
        let t = cargo_test(out);
        let got: Vec<(&str, &str)> = t.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(
            got,
            vec![
                ("ac_0001_03_end_to_end", "pass"),
                ("pricing::tests::ac_0001_02_floor", "fail"),
                ("tests::ac_0001_01_rounds", "fail"),
                ("tests::panics", "pass"),
                ("tests::slow", "skip"),
            ]
        );
        let r = |ac: &str, test: &str, file: &str| TestRef { ac: ac.into(), test: test.into(), file: file.into() };
        let mut tests = t.clone();
        tests.insert("other::tests::ac_0001_02_floor".into(), "pass".into());
        tests.insert("tests::ac_0001_04_x".into(), "pass".into());
        tests.insert("TestAC_0001_05".into(), "pass".into());
        let acs: Vec<String> = ["AC-0001-01", "AC-0001-02", "AC-0001-03", "AC-0001-04", "AC-0001-05", "AC-0001-06"].iter().map(|s| s.to_string()).collect();
        let refs = [
            r("AC-0001-01", "tests::ac_0001_01_rounds", "src/lib.rs"),
            // 同じ名前が別のモジュールにもある：ファイルのモジュールのパスで絞る
            r("AC-0001-02", "tests::ac_0001_02_floor", "src/other.rs"),
            r("AC-0001-03", "ac_0001_03_end_to_end", "tests/it.rs"),
            // 関数の名前だけでも、パスの最後と一致すれば当たる
            r("AC-0001-04", "ac_0001_04_x", "src/lib.rs"),
            r("AC-0001-05", "TestAC_0001_05", "x_test.go"),
            r("AC-0001-06", "s::ac_0001_04_x", "src/lib.rs"),
        ];
        let got = results(&acs, &refs, &tests);
        for (k, v) in [("AC-0001-01", "fail"), ("AC-0001-02", "pass"), ("AC-0001-03", "pass"), ("AC-0001-04", "pass"), ("AC-0001-05", "pass"), ("AC-0001-06", "not_run")] {
            assert_eq!(got[k], v, "{k}");
        }
    }
}

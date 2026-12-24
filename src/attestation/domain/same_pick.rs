//! 方針 SamePick（POL-0402-SAME-PICK）：再実行するテストを、受領証のコミットとテストの名前だけから選ぶ。

use crate::foundation::domain::digest::sha256_hex;

/// tests から count 件を選び、名前の順に返す。同じコミットと同じ数なら、いつも同じ組になる。
/// 「コミット・NUL・テストの名前」の sha256 の先頭 8 バイトを整数とみなし、小さいものから選ぶ。
pub fn pick(tests: &[String], commit: &str, count: usize) -> Vec<String> {
    // 16 進の文字列は、桁数が同じなので、文字の順が整数の順と同じになる
    let order = |test: &String| sha256_hex(format!("{commit}\0{test}").as_bytes())[..16].to_string();
    let mut picked = tests.to_vec();
    picked.sort();
    if count < picked.len() {
        picked.sort_by_cached_key(order);
        picked.truncate(count);
        picked.sort();
    }
    picked
}

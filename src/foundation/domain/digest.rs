//! ハッシュ値と、改行の違いを除いた比較。

use std::borrow::Cow;

use sha1_smol::Sha1;
use sha2::{Digest, Sha256};

/// git のブロブ ID（git hash-object と同じ値）。渡したバイト列のまま計算する。
/// 案件のファイルのハッシュ値には、改行の設定も見る `infrastructure::git::file_blob_id` を使う。
pub fn blob_id(content: &[u8]) -> String {
    let mut h = Sha1Hasher::new();
    h.update(format!("blob {}\0", content.len()).as_bytes());
    h.update(content);
    h.finish()
}

/// sha256 の 16 進 64 桁。
pub fn sha256_hex(content: &[u8]) -> String {
    Sha256::digest(content).iter().map(|b| format!("{b:02x}")).collect()
}

/// `sha256:` を付けた sha256。
pub fn sha256_labeled(content: &[u8]) -> String {
    format!("sha256:{}", sha256_hex(content))
}

/// 続けて足していける sha1。複数のファイルから 1 つの値を求めるときに使う。
#[derive(Default)]
pub struct Sha1Hasher(Sha1);

impl Sha1Hasher {
    pub fn new() -> Sha1Hasher {
        Sha1Hasher::default()
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    /// 16 進 40 桁の値にする。
    pub fn finish(self) -> String {
        self.0.digest().to_string()
    }
}

/// CRLF を LF にする。NUL を含むもの（バイナリ）は変えない。
pub fn lf(b: &[u8]) -> Cow<'_, [u8]> {
    if b.contains(&0) || !b.windows(2).any(|w| w == b"\r\n") {
        return Cow::Borrowed(b);
    }
    let kept = b.iter().enumerate().filter(|&(i, &c)| !(c == b'\r' && b.get(i + 1) == Some(&b'\n')));
    Cow::Owned(kept.map(|(_, &c)| c).collect())
}

/// 中身が同じか。改行の違い（CRLF と LF）だけなら、同じとみなす。
pub fn same_text(a: &[u8], b: &[u8]) -> bool {
    a == b || lf(a) == lf(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        // git hash-object --stdin </dev/null と、printf 'hello\n' | git hash-object --stdin の値
        assert_eq!(blob_id(b""), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
        assert_eq!(blob_id(b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a");
        assert_eq!(sha256_labeled(b""), "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    #[test]
    fn newline_difference_is_ignored_except_in_binary() {
        assert_eq!(lf(b"a\r\nb\rc\n").as_ref(), b"a\nb\rc\n");
        assert!(same_text(b"a\r\n", b"a\n"));
        assert!(!same_text(b"\0a\r\n", b"\0a\n"));
    }
}

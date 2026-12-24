//! ファイルのハッシュ値。git のブロブ ID と同じ求め方にして、git の中の内容と照合できるようにする。

use std::fmt;

use crate::foundation::domain::digest::{blob_id, lf};

/// ファイルのハッシュ値（git のブロブ ID）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentDigest(String);

impl ContentDigest {
    /// 中身のハッシュ値。converts_newlines は、git が CRLF を LF に直して入れる設定（core.autocrlf）か。
    /// 直す設定なら、手元の CRLF を LF にしてから求めるので、どの環境で取り出しても同じ値になる。
    pub fn of(content: &[u8], converts_newlines: bool) -> ContentDigest {
        ContentDigest(if converts_newlines { blob_id(&lf(content)) } else { blob_id(content) })
    }

    /// 記録や詳細に書いてある値を、ハッシュ値とみなす。
    pub fn written(value: &str) -> ContentDigest {
        ContentDigest(value.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ContentDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// ファイルと、そのハッシュ値。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDigest {
    pub path: String,
    pub digest: ContentDigest,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_newlines_only_when_git_does() {
        let (crlf, lf) = (b"a\r\nb\r\n", b"a\nb\n");
        assert_eq!(ContentDigest::of(crlf, true), ContentDigest::of(lf, false));
        assert_ne!(ContentDigest::of(crlf, false), ContentDigest::of(lf, false));
        assert_eq!(ContentDigest::of(b"", false).as_str(), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
    }
}

//! 値オブジェクト CodeDigest：検査範囲のコード全体のハッシュ値。

use std::fmt;

use crate::foundation::domain::digest::Sha1Hasher;

/// 検査範囲のコード全体のハッシュ値（sha1 の 16 進 40 桁）。AI レビューの後にコードが変わったかを調べるのに使う。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CodeDigest(String);

impl CodeDigest {
    /// ファイルのパスと git のブロブ ID の組から求める。渡した順は値に影響しない。
    pub fn of(files: impl IntoIterator<Item = (String, String)>) -> CodeDigest {
        let mut files: Vec<(String, String)> = files.into_iter().collect();
        files.sort();
        let mut hasher = Sha1Hasher::new();
        for (path, blob) in files {
            hasher.update(format!("{path}\0{blob}\n").as_bytes());
        }
        CodeDigest(hasher.finish())
    }

    /// 記録に書いてある値を、ハッシュ値とみなす。
    pub fn written(value: &str) -> CodeDigest {
        CodeDigest(value.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CodeDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

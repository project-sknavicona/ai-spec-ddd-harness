//! 値オブジェクト SourceDigest：出典のファイルのハッシュ値。目視が古いかを調べるのに使う。

use std::fmt;

use crate::foundation::domain::digest::sha256_labeled;

/// 出典のファイルのハッシュ値（`sha256:<16 進 64 桁>`）。改行は直さずに求める。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SourceDigest(String);

impl SourceDigest {
    pub fn of(content: &[u8]) -> SourceDigest {
        SourceDigest(sha256_labeled(content))
    }

    /// 目視に書いてある値を、ハッシュ値とみなす。形は調べない（今の値と違えば、古いと分かるため）。
    pub fn written(value: &str) -> SourceDigest {
        SourceDigest(value.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SourceDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

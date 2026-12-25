//! ソースの文字コードを UTF-8 に直す。

use encoding_rs::{EUC_JP, Encoding, SHIFT_JIS};

use crate::foundation::domain::text::quote;

/// encoding（`utf-8`・`shift_jis`・`euc-jp`。空なら `utf-8`）で書かれたバイト列を文字列にする。
///
/// UTF-8 は、読めないバイトがあれば誤りにする。Shift_JIS と EUC-JP は、読めないバイトを U+FFFD に置き換えて読み続ける。
/// Shift_JIS は、Windows の拡張文字（CP932）も読む。
pub fn decode(bytes: &[u8], encoding: &str) -> Result<String, String> {
    let replacing = |encoding: &'static Encoding| encoding.decode_without_bom_handling(bytes).0.into_owned();
    match encoding {
        "" | "utf-8" => {
            let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
            std::str::from_utf8(bytes).map(str::to_string).map_err(|_| "UTF-8 として読めない".to_string())
        }
        "shift_jis" => Ok(replacing(SHIFT_JIS)),
        "euc-jp" => Ok(replacing(EUC_JP)),
        _ => Err(format!("文字コード {} は読めない", quote(encoding))),
    }
}

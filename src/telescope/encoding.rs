//! ソースの文字コードを UTF-8 に直す。

/// enc（utf-8 / shift_jis / euc-jp。空なら utf-8）で書かれたバイト列を UTF-8 の文字列にする。
/// 変換できないときは Err を返す（そのファイルは未観測になる）。
pub fn decode(b: &[u8], enc: &str) -> Result<String, String> {
    match enc {
        "" | "utf-8" => {
            let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
            String::from_utf8(b.to_vec()).map_err(|_| "UTF-8 として読めない".to_string())
        }
        // Linux 向けの NetCOBOL の Shift_JIS は、Windows の拡張文字（CP932）を含むことが多いので、
        // CP932 の文字を含む Shift_JIS（WHATWG の Shift_JIS）で読む。
        "shift_jis" => strict(encoding_rs::SHIFT_JIS, b).map_err(|e| format!("Shift_JIS として読めない: {e}")),
        "euc-jp" => strict(encoding_rs::EUC_JP, b).map_err(|e| format!("EUC-JP として読めない: {e}")),
        _ => Err(format!("文字コード {} は読めない", crate::util::q(enc))),
    }
}

/// Go の x/text と同じく、変換できないバイトは U+FFFD に置き換える。
fn strict(enc: &'static encoding_rs::Encoding, b: &[u8]) -> Result<String, String> {
    let (s, _) = enc.decode_without_bom_handling(b);
    Ok(s.into_owned())
}

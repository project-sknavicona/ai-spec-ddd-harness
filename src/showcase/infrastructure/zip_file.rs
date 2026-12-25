//! zip のファイル。圧縮せず、時刻は 0 にする。名前は UTF-8 で書く。

use std::io;
use std::path::Path;

use crate::foundation::infrastructure::files::replace;

/// 展開に要る zip の仕様のバージョン（2.0）。
const VERSION: u16 = 20;
/// 名前が UTF-8 であることを表すフラグ。
const UTF8_NAME: u16 = 0x0800;
/// zip を作った環境。3 は Unix。0（DOS）にすると、macOS と Ubuntu の unzip が UTF-8 の名前を DOS の文字コードとして変換し、日本語の名前が壊れる。
const MADE_ON_UNIX: u16 = 3 << 8;
/// ファイルの属性。上位 16 ビットが Unix のモードで、通常のファイル、rw-r--r--。0 のままだと、展開したファイルを読めない。
const ATTRIBUTES: u32 = 0o100_644 << 16;

/// zip を書く。途中で失敗しても、書きかけのファイルを path に残さない。
pub fn write(path: &Path, files: &[(String, Vec<u8>)]) -> io::Result<()> {
    replace(path, "zip.part", archive(files)?)
}

/// zip の中身。
fn archive(files: &[(String, Vec<u8>)]) -> io::Result<Vec<u8>> {
    let too_big = |_| io::Error::other("4 GB を超えるので、zip にできません");
    let count = u16::try_from(files.len()).map_err(|_| io::Error::other("ファイルが多すぎます"))?;
    let mut zip = vec![];
    let mut directory = vec![];
    for (name, content) in files {
        let offset = u32::try_from(zip.len()).map_err(too_big)?;
        let size = u32::try_from(content.len()).map_err(too_big)?;
        let name_length = u16::try_from(name.len()).map_err(|_| io::Error::other(format!("名前が長すぎます：{name}")))?;
        // 両方の見出しに共通の部分：バージョン、フラグ、圧縮の方法（0 は無圧縮）、時刻、CRC、大きさ、名前と拡張の長さ
        let mut entry = vec![];
        entry.extend([VERSION, UTF8_NAME, 0].map(u16::to_le_bytes).as_flattened());
        entry.extend([0, crc32(content), size, size].map(u32::to_le_bytes).as_flattened());
        entry.extend([name_length, 0].map(u16::to_le_bytes).as_flattened());

        zip.extend(b"PK\x03\x04");
        zip.extend(&entry);
        zip.extend(name.as_bytes());
        zip.extend(content);

        directory.extend(b"PK\x01\x02");
        directory.extend((MADE_ON_UNIX | VERSION).to_le_bytes());
        directory.extend(&entry);
        // 注記の長さ、ディスクの番号、内部の属性
        directory.extend([0; 6]);
        directory.extend(ATTRIBUTES.to_le_bytes());
        directory.extend(offset.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let place = [u32::try_from(directory.len()).map_err(too_big)?, u32::try_from(zip.len()).map_err(too_big)?];
    zip.extend(directory);
    zip.extend(b"PK\x05\x06\0\0\0\0");
    zip.extend([count, count].map(u16::to_le_bytes).as_flattened());
    zip.extend(place.map(u32::to_le_bytes).as_flattened());
    zip.extend([0, 0]);
    Ok(zip)
}

fn crc32(content: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|index| {
        (0..8).fold(index as u32, |crc, _| if crc & 1 == 1 { 0xedb8_8320 ^ (crc >> 1) } else { crc >> 1 })
    });
    !content.iter().fold(!0, |crc, byte| table[((crc ^ u32::from(*byte)) & 0xff) as usize] ^ (crc >> 8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_checksum() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn layout() {
        let zip = archive(&[("あ".into(), b"hello".to_vec())]).unwrap();
        // 見出し 30・名前 3・中身 5、一覧 46・名前 3、終わり 22
        assert_eq!(zip.len(), 38 + 49 + 22);
        assert_eq!((&zip[..4], &zip[38..42], &zip[87..91]), (&b"PK\x03\x04"[..], &b"PK\x01\x02"[..], &b"PK\x05\x06"[..]));
        assert_eq!(&zip[33..38], b"hello");
        // 一覧の、作った環境（Unix）とファイルのモード
        assert_eq!((zip[43], &zip[76..80]), (3, &ATTRIBUTES.to_le_bytes()[..]));
    }
}

//! 音声（WAV）を MP3 にする。

use rusty_mp3::{Mp3Encoder, Mp3EncoderConfig};

const KBPS: u32 = 48;

/// 16 ビットの PCM の WAV を MP3 にする。
pub fn from_wav(wav: &[u8]) -> Result<Vec<u8>, String> {
    let pcm = read_wav(wav)?;
    let mut encoder = Mp3Encoder::new(Mp3EncoderConfig { bitrate_kbps: KBPS, vbr_quality: None });
    encoder.push_pcm_s16le(pcm.samples, pcm.channels, pcm.rate).map_err(|e| format!("MP3 にできません：{e:?}"))?;
    encoder.finish();
    let mut out = vec![];
    while let Ok(packet) = encoder.next_packet() {
        out.extend_from_slice(&packet);
    }
    if out.is_empty() { Err("MP3 が空です".into()) } else { Ok(out) }
}

struct Pcm<'a> {
    channels: u16,
    rate: u32,
    samples: &'a [u8],
}

fn read_wav(wav: &[u8]) -> Result<Pcm<'_>, String> {
    if wav.len() < 12 || !wav.starts_with(b"RIFF") || &wav[8..12] != b"WAVE" {
        return Err("WAV ではありません".into());
    }
    let (mut format, mut samples) = (None, None);
    let mut rest = &wav[12..];
    while let Some((head, body)) = rest.split_at_checked(8) {
        let length = u32_at(head, 4) as usize;
        let content = &body[..length.min(body.len())];
        match &head[..4] {
            b"fmt " => format = Some(content),
            b"data" => samples = Some(content),
            _ => {}
        }
        // 長さが奇数の部分の後ろには、1 バイトの空きがある
        rest = body.get(length.saturating_add(length & 1)..).unwrap_or_default();
    }
    let (Some(format), Some(samples)) = (format, samples) else { return Err("WAV に fmt か data がありません".into()) };
    if format.len() < 16 {
        return Err("WAV の fmt が短すぎます".into());
    }
    let (kind, channels, bits) = (u16_at(format, 0), u16_at(format, 2), u16_at(format, 14));
    if kind != 1 || bits != 16 || channels == 0 {
        return Err(format!("16 ビットの PCM ではありません（形式 {kind}・{bits} ビット・{channels} チャンネル）"));
    }
    Ok(Pcm { channels, rate: u32_at(format, 4), samples })
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(bits: u16) -> Vec<u8> {
        let mut out = b"RIFF\0\0\0\0WAVELIST\x03\0\0\0abc\0fmt \x10\0\0\0".to_vec();
        for part in [&1u16.to_le_bytes()[..], &1u16.to_le_bytes(), &16000u32.to_le_bytes(), &32000u32.to_le_bytes(), &2u16.to_le_bytes(), &bits.to_le_bytes()] {
            out.extend_from_slice(part);
        }
        out.extend_from_slice(b"data\x80\x3e\0\0");
        out.resize(out.len() + 16000, 0);
        out
    }

    #[test]
    fn encodes_pcm() {
        let mp3 = from_wav(&wav(16)).unwrap();
        assert!(mp3.len() > 1000 && mp3.len() < 16000, "{}", mp3.len());
    }

    #[test]
    fn refuses_other_forms() {
        assert_eq!(from_wav(b"abc").unwrap_err(), "WAV ではありません");
        assert_eq!(from_wav(b"RIFF\0\0\0\0WAVE").unwrap_err(), "WAV に fmt か data がありません");
        assert!(from_wav(&wav(8)).unwrap_err().contains("8 ビット"));
    }
}

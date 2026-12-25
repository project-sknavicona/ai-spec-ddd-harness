//! 資料のサーバーが答える URL。ここに無い場所と、公開しないファイルには答えない。

/// 要求された資料。値は、`%XX` を戻した文字列。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageUrl {
    /// 最初のページ
    Top,
    Stories,
    Story(String),
    Demos,
    /// `demo/` の中のファイル
    DemoFile(String),
    /// 仕様の全体像
    Index,
    /// 全工程の要判断事項の一覧
    Decisions,
    /// 工程成果物 1 つの要判断事項の一覧。変更要求のページに使う
    Sheet(String),
    Checks(String),
    /// 全文の一部。part は、ページの分け方の鍵
    Detail { bundle: String, part: String },
    Overview(String),
    Raw(String),
    /// 設計判断の記録
    Adr(String),
    SearchIndex,
    Map,
    Visual,
    /// 図の読み上げの音声のファイル名
    Audio(String),
}

impl PageUrl {
    /// 要求の行に書かれた場所（`/s/model?x=1` など）を読む。資料に無い場所なら None。
    pub fn parse(target: &str) -> Option<PageUrl> {
        let path = decode(target.split('?').next().unwrap_or_default());
        let fixed = match path.as_str() {
            "/" => Some(PageUrl::Top),
            "/st/" => Some(PageUrl::Stories),
            "/demo/" => Some(PageUrl::Demos),
            "/spec/" => Some(PageUrl::Index),
            "/j/" => Some(PageUrl::Decisions),
            "/search.js" => Some(PageUrl::SearchIndex),
            "/m/" => Some(PageUrl::Map),
            "/v/" => Some(PageUrl::Visual),
            _ => None,
        };
        fixed.or_else(|| PageUrl::named(path.strip_prefix('/')?))
    }

    /// 名前の付いた資料。kind は、はじめの `/` の前。
    fn named(path: &str) -> Option<PageUrl> {
        let (kind, name) = path.split_once('/')?;
        let name = name.to_string();
        Some(match kind {
            "st" => PageUrl::Story(name),
            "demo" => PageUrl::DemoFile(name),
            // 工程ごとの一覧は、全工程で 1 つのページにまとめてある
            "b" if !name.is_empty() && !name.contains(':') && !name.contains("%3A") => PageUrl::Decisions,
            "b" => PageUrl::Sheet(name),
            "c" => PageUrl::Checks(name),
            "d" => {
                let (bundle, part) = name.rsplit_once('/')?;
                PageUrl::Detail { bundle: bundle.into(), part: part.into() }
            }
            "s" => PageUrl::Overview(name),
            "r" => PageUrl::Raw(name),
            "a" => PageUrl::Adr(name),
            "audio" => PageUrl::Audio(name),
            _ => return None,
        })
    }
}

/// `%XX` を 1 回だけ戻す。正しくない `%XX` は、そのままの文字とする。
fn decode(path: &str) -> String {
    let mut decoded = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let hex = after.get(..2).filter(|_| first == b'%').and_then(|hex| std::str::from_utf8(hex).ok());
        match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) => {
                decoded.push(byte);
                rest = &after[2..];
            }
            None => {
                decoded.push(first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// `demo/` の中の公開してよいファイルの、Content-Type。公開しないもの（台本の YAML、`demo/` の外を指すパスなど）なら None。
pub fn public_demo_type(path: &str) -> Option<&'static str> {
    if path.is_empty() || path.contains("..") || path.starts_with('/') || path.contains('\\') {
        return None;
    }
    Some(match path.rsplit('.').next()? {
        "html" => "text/html; charset=utf-8",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}

/// 図の読み上げの音声のファイル名（`<16 桁の 16 進>.wav`）か。
pub fn is_audio_name(name: &str) -> bool {
    name.strip_suffix(".wav").is_some_and(|stem| stem.len() == 16 && stem.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_once() {
        assert_eq!(PageUrl::parse("/b/change%3ACHG-0001"), Some(PageUrl::Sheet("change:CHG-0001".into())));
        assert_eq!(PageUrl::parse("/s/%E3%81%82?x=1"), Some(PageUrl::Overview("あ".into())));
        assert_eq!(PageUrl::parse("/s/x%2"), Some(PageUrl::Overview("x%2".into())));
        assert_eq!(PageUrl::parse("/s/x%あ"), Some(PageUrl::Overview("x%あ".into())));
        assert_eq!(PageUrl::parse("/b/change%253ACHG-0001"), Some(PageUrl::Sheet("change%3ACHG-0001".into())));
    }

    #[test]
    fn unknown_places() {
        for target in ["", "x", "/st", "/d/feature", "/none", "/none/x", "//", "http://x/"] {
            assert_eq!(PageUrl::parse(target), None, "{target}");
        }
        assert_eq!(PageUrl::parse("/b/zzz"), Some(PageUrl::Decisions));
        assert_eq!(PageUrl::parse("/d/a/b/"), Some(PageUrl::Detail { bundle: "a/b".into(), part: String::new() }));
    }

    #[test]
    fn only_shown_files_of_demo_are_public() {
        for path in ["", "../a.png", "a/../b.png", "/etc/a.png", "a\\b.png", "product.yaml", ".gitignore", "a.HTML", "html/x"] {
            assert_eq!(public_demo_type(path), None, "{path}");
        }
        assert_eq!(public_demo_type("assets/a.png"), Some("image/png"));
        assert!(is_audio_name("0123456789abcdef.wav") && !is_audio_name("xyz.wav") && !is_audio_name("0123456789abcdef.mp3"));
    }
}

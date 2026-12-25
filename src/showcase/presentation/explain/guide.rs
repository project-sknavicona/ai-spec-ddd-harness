//! 設計資料のページに足す、使い方の案内。

const GUIDE_CSS: &str = include_str!("guide.css");
const GUIDE_JS: &str = include_str!("guide.js");

/// 案内の見た目と動き。ページの終わりに差し込む。
pub fn guide_html() -> String {
    format!("<style>{GUIDE_CSS}</style><script>{GUIDE_JS}</script>")
}

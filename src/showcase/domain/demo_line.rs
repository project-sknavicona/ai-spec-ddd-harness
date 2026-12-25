//! デモのセリフ：字幕と音声の単位。

use crate::yaml_fields;

/// セリフの字幕の長さの上限（字）。
pub const MAX_LINE_CHARS: usize = 90;
/// セリフとセリフの間（ミリ秒）。画面のスクリプト（demo_page/player.js）の GAP と同じ値にする。
const GAP_MS: i64 = 350;
/// 音声が無いときの、字幕 1 字の時間（ミリ秒）。
const CHAR_MS: i64 = 150;
/// 音声が無いときの、字幕の最短の時間（ミリ秒）。
const SHORTEST_MS: i64 = 1200;

/// セリフ 1 つ。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    /// 字幕
    pub text: String,
    /// 読み。字幕と違うときだけ書く
    pub say: String,
    /// 話している間に強調する場所。空白で区切って複数書ける。
    /// html は data-k の値、terminal は行の範囲（`2-3`）、image は % で `左,上,幅,高さ`
    pub focus: String,
}

yaml_fields!(Line { text: "text", say: "say", focus: "focus" });

impl Line {
    /// 字幕だけのセリフ。
    pub fn of(text: impl Into<String>) -> Line {
        Line { text: text.into(), ..Default::default() }
    }

    /// 音声が無いときに、字幕を出す時間（ミリ秒）。空白は数えない。
    pub fn subtitle_ms(&self) -> i64 {
        let chars = self.text.chars().filter(|c| !c.is_whitespace()).count();
        (chars as i64 * CHAR_MS).max(SHORTEST_MS)
    }
}

/// セリフを順に話す長さ（ミリ秒）。セリフごとに、次までの間を足す。
pub fn spoken_ms(lines: &[Line]) -> i64 {
    lines.iter().map(|line| line.subtitle_ms() + GAP_MS).sum()
}

/// 「。」と改行で、1 文ずつに分ける。かっこの中の「。」では分けない。
pub fn sentences(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut start = 0;
    let mut open = 0i32;
    for (at, c) in text.char_indices() {
        match c {
            '「' | '『' | '（' | '(' => open += 1,
            '」' | '』' | '）' | ')' => open -= 1,
            _ => {}
        }
        if c == '\n' || (c == '。' && open <= 0) {
            let end = at + c.len_utf8();
            out.push(&text[start..end]);
            start = end;
        }
    }
    out.push(&text[start..]);
    out.into_iter().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// 字幕と読みを、1 文ずつのセリフに分ける。文の数が違えば対応が決まらないので、全体を 1 つのセリフにする。
pub fn split_lines(text: &str, say: &str) -> Vec<Line> {
    let texts = sentences(text);
    if say.trim().is_empty() {
        return texts.into_iter().map(Line::of).collect();
    }
    let says = sentences(say);
    if says.len() != texts.len() {
        return vec![Line { say: say.trim().into(), ..Line::of(text.trim()) }];
    }
    texts.into_iter().zip(says).map(|(text, say)| Line { say, ..Line::of(text) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_keep_brackets_together() {
        assert_eq!(sentences("一つ目。「引用。」の後。三つ目"), ["一つ目。", "「引用。」の後。", "三つ目"]);
        assert_eq!(sentences("）a。b（c\nd（。e） "), ["）a。", "b（c", "d（。e）"]);
        assert!(sentences(" \n ").is_empty());
    }

    #[test]
    fn says_follow_texts_only_when_counts_match() {
        let pairs = |text: &str, say: &str| split_lines(text, say).into_iter().map(|l| (l.text, l.say)).collect::<Vec<_>>();
        assert_eq!(pairs("A。B。", "えー。びー。"), [("A。".into(), "えー。".into()), ("B。".into(), "びー。".to_string())]);
        assert_eq!(pairs(" A。B。", "まとめて。"), [("A。B。".to_string(), "まとめて。".to_string())]);
    }

    #[test]
    fn subtitle_time() {
        assert_eq!(Line::of("短 い").subtitle_ms(), 1200);
        assert_eq!(spoken_ms(&[Line::of("あ".repeat(50))]), 7850);
    }
}

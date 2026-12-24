//! コードから、利用者に見える文（文字列と、HTML の本文）だけを取り出す。
//! ほかの文字は空白に置き換え、改行は残すので、行番号はもとのファイルと同じになる。
//! 言語ごとの細かい書き方（Rust の生文字列など）は近似で読む。候補を示すためだけに使い、判定には使わない。

use super::wording_target::CodeStyle;

/// 文字列か本文だけを残した文を返す。
pub fn visible_text(style: CodeStyle, source: &str) -> String {
    let mut reader = Reader { rest: source, out: String::with_capacity(source.len()) };
    match style {
        CodeStyle::Markup => reader.markup(),
        _ => reader.code(style),
    }
    reader.out
}

struct Reader<'a> {
    rest: &'a str,
    out: String,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    /// 1 文字進む。show なら文字を残し、そうでなければ空白にする。
    fn step(&mut self, show: bool) {
        let Some(c) = self.peek() else { return };
        self.out.push(if show || c == '\n' { c } else { ' ' });
        self.rest = &self.rest[c.len_utf8()..];
    }

    fn hide(&mut self, chars: usize) {
        (0..chars).for_each(|_| self.step(false));
    }

    /// end の前まで隠す。無ければ最後まで。
    fn hide_until(&mut self, end: &str) {
        let length = self.rest.find(end).unwrap_or(self.rest.len());
        self.hide(self.rest[..length].chars().count());
    }

    fn markup(&mut self) {
        while let Some(c) = self.peek() {
            if c != '<' {
                self.step(true);
                continue;
            }
            let hidden_element = ["script", "style"].into_iter().find(|name| starts_with_ignoring_case(&self.rest[1..], name));
            self.hide_until(">");
            self.step(false);
            if let Some(name) = hidden_element {
                let end = format!("</{name}>");
                while !self.rest.is_empty() && !starts_with_ignoring_case(self.rest, &end) {
                    self.step(false);
                }
                // 終了のタグの < を隠す。残りは、次の文字から本文として読む
                self.step(false);
            }
        }
    }

    fn code(&mut self, style: CodeStyle) {
        let (line_comment, has_block_comment) = if style == CodeStyle::Hash { ("#", false) } else { ("//", true) };
        while let Some(c) = self.peek() {
            if self.rest.starts_with(line_comment) {
                self.hide_until("\n");
            } else if has_block_comment && self.rest.starts_with("/*") {
                self.hide_until("*/");
                self.hide(2);
            } else if style == CodeStyle::Rust && c == '\'' {
                self.hide(rust_quote_length(self.rest));
            } else if matches!(c, '"' | '`' | '\'') {
                self.string(c);
            } else {
                self.step(false);
            }
        }
    }

    /// 引用符で囲んだ文字列。`\n` などのエスケープは、文の区切りになるように空白にする。
    fn string(&mut self, quote: char) {
        self.step(false);
        while let Some(c) = self.peek() {
            if c == quote {
                self.step(false);
                return;
            }
            let escaped = c == '\\' && quote != '`' && self.rest.len() > 1;
            if escaped { self.hide(2) } else { self.step(true) }
        }
    }
}

/// Rust の `'` から始まる部分の文字数。文字（`'"'`・`'\n'`）なら全体、ライフタイムなら `'` だけ。
/// 文字の中の引用符を、文字列の始まりと間違えないために使う。
fn rust_quote_length(rest: &str) -> usize {
    let chars: Vec<char> = rest.chars().take(12).collect();
    match chars.get(1) {
        Some('\\') => chars[2..].iter().position(|c| *c == '\'').map_or(1, |at| at + 3),
        _ if chars.get(2) == Some(&'\'') => 3,
        _ => 1,
    }
}

fn starts_with_ignoring_case(text: &str, start: &str) -> bool {
    text.get(..start.len()).is_some_and(|head| head.eq_ignore_ascii_case(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(style: CodeStyle, source: &str) -> Vec<String> {
        let text = visible_text(style, source);
        assert_eq!((text.lines().count(), text.chars().count()), (source.lines().count(), source.chars().count()));
        text.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn strings_of_each_style() {
        assert_eq!(shown(CodeStyle::Slash, "// あ\nf(\"い\\nう\" + `え\\n`)\n/* お\n\"か\" */\nx = 'き'"), ["い", "う", "え\\n", "き"]);
        assert_eq!(shown(CodeStyle::Hash, "# あ\np('い') // \"う\"\n"), ["い", "う"]);
        let rust = "fn f<'a>(x: &'a str) {} // \"あ\nlet q = '\"'; let e = '\\''; let s = \"い\";";
        assert_eq!(shown(CodeStyle::Rust, rust), ["い"]);
    }

    #[test]
    fn unclosed_parts_run_to_the_end() {
        assert_eq!(shown(CodeStyle::Slash, "\"あ"), ["あ"]);
        assert_eq!(shown(CodeStyle::Slash, "/* あ"), Vec::<String>::new());
        assert_eq!(shown(CodeStyle::Slash, "\"あ\\"), ["あ\\"]);
        assert_eq!(shown(CodeStyle::Markup, "あ<b い"), ["あ"]);
    }
}

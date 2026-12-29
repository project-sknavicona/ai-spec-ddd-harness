//! Bash のコマンドの文字列を、字句に分ける。
//! 文字列の一部だけを探すと、引用符の中に書いた語まで拒否するので、コマンドごとの語に分けてから調べる。
//! 変数・別名・`bash -c` の中身などは読まない。読めない書き込みは、実行の後の検査で見つける。

/// コマンド 1 つ。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellCommand {
    /// コマンドの名前と引数
    pub words: Vec<String>,
    /// `>`・`>>`・`>|`・`>& ファイル` の行き先
    pub redirects: Vec<String>,
}

/// コマンドの文字列を、`;`・`&`・`|`・改行・括弧などで区切ったコマンドの列にする。
pub fn read_commands(line: &str) -> Vec<ShellCommand> {
    let mut reader = Reader { rest: line.as_bytes(), word: None, redirecting: false, current: ShellCommand::default(), commands: vec![] };
    while let Some(byte) = reader.take() {
        reader.read(byte);
    }
    reader.end_command();
    reader.commands
}

struct Reader<'a> {
    rest: &'a [u8],
    /// 読みかけの語。`''` のような空の語も語なので、語の外（None）と区別する
    word: Option<Vec<u8>>,
    /// 次の語が `>` の行き先か。`>& $(…)` の中のコマンドを行き先と読まないよう、区切りで終わる
    redirecting: bool,
    current: ShellCommand,
    commands: Vec<ShellCommand>,
}

impl Reader<'_> {
    fn take(&mut self) -> Option<u8> {
        let (&first, rest) = self.rest.split_first()?;
        self.rest = rest;
        Some(first)
    }

    /// 続きが byte なら読み飛ばす。
    fn skip(&mut self, byte: u8) -> bool {
        let found = self.rest.first() == Some(&byte);
        if found {
            self.rest = &self.rest[1..];
        }
        found
    }

    fn read(&mut self, byte: u8) {
        match byte {
            b'\\' => self.escaped(),
            b'\'' => self.single_quoted(),
            b'"' => self.double_quoted(),
            b' ' | b'\t' | b'<' => self.end_word(),
            b';' | b'\n' | b'&' | b'|' | b'(' | b')' | b'`' => self.end_command(),
            b'$' if self.skip(b'(') => self.end_command(),
            b'>' => self.redirect(),
            // `2>` の 2 は、出力の番号なので語にしない
            b'0'..=b'9' if self.word.is_none() && self.rest.first() == Some(&b'>') => {}
            _ => self.word().push(byte),
        }
    }

    fn word(&mut self) -> &mut Vec<u8> {
        self.word.get_or_insert_default()
    }

    /// 逆スラッシュの次の文字を、そのまま語に入れる。
    fn escaped(&mut self) {
        let byte = self.take().unwrap_or(b'\\');
        self.word().push(byte);
    }

    fn single_quoted(&mut self) {
        let end = self.rest.iter().position(|b| *b == b'\'').unwrap_or(self.rest.len());
        let (quoted, rest) = self.rest.split_at(end);
        self.word().extend_from_slice(quoted);
        self.rest = rest;
        self.skip(b'\'');
    }

    fn double_quoted(&mut self) {
        self.word();
        while let Some(byte) = self.take() {
            match byte {
                b'"' => return,
                b'\\' => self.escaped(),
                _ => self.word().push(byte),
            }
        }
    }

    /// `>&2` のような番号への出力と `>&-` は、書き込みにせず、語にも入れない。`>& ファイル` は、ファイルへの書き込みになる。
    fn redirect(&mut self) {
        self.end_word();
        let _ = self.skip(b'>') || self.skip(b'|');
        let is_descriptor = self.skip(b'&') && self.skip_descriptor();
        self.redirecting = !is_descriptor;
    }

    /// 続きが、出力の番号か `-` だけの語なら読み飛ばす。前の空白は、あってもよい。
    fn skip_descriptor(&mut self) -> bool {
        let blanks = self.rest.iter().take_while(|b| b" \t".contains(b)).count();
        let word = &self.rest[blanks..];
        let digits = word.iter().take_while(|b| b.is_ascii_digit()).count();
        let length = if digits == 0 && word.first() == Some(&b'-') { 1 } else { digits };
        let (descriptor, rest) = word.split_at(length);
        let found = !descriptor.is_empty() && rest.first().is_none_or(|b| b" \t\n;&|()<>`".contains(b));
        if found {
            self.rest = rest;
        }
        found
    }

    fn end_word(&mut self) {
        let Some(word) = self.word.take() else { return };
        let word = String::from_utf8_lossy(&word).into_owned();
        let into = if std::mem::take(&mut self.redirecting) { &mut self.current.redirects } else { &mut self.current.words };
        into.push(word);
    }

    fn end_command(&mut self) {
        self.end_word();
        self.redirecting = false;
        let command = std::mem::take(&mut self.current);
        if command != ShellCommand::default() {
            self.commands.push(command);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<Vec<String>> {
        read_commands(line).into_iter().map(|c| c.words).collect()
    }

    #[test]
    fn quotes_and_separators() {
        assert_eq!(words(r#"echo "a \"b\";c" 'd;e' \;f ''"#), [["echo", "a \"b\";c", "d;e", ";f", ""]]);
        assert_eq!(words("a && b|c;d\ne"), [["a"], ["b"], ["c"], ["d"], ["e"]]);
        assert_eq!(words("x=$(a b) `c`"), [vec!["x="], vec!["a", "b"], vec!["c"]]);
        assert_eq!(words("日本語 \\あ 'い"), [["日本語", "あ", "い"]]);
    }

    #[test]
    fn redirects() {
        let command = |line: &str| read_commands(line).remove(0);
        assert_eq!(command("echo x > a 2>/dev/null >>b").redirects, ["a", "/dev/null", "b"]);
        assert_eq!(command("t 2>&1 >out"), ShellCommand { words: vec!["t".into()], redirects: vec!["out".into()] });
        for (line, words, redirects) in [
            ("t 2>&- a", &["t", "a"][..], &[][..]),
            ("t >&2; u", &["t"], &[]),
            ("t 2>& 1 a", &["t", "a"], &[]),
            ("t >& - a", &["t", "a"], &[]),
            ("t >| out a", &["t", "a"], &["out"]),
            ("t >& out a", &["t", "a"], &["out"]),
            ("t >&out", &["t"], &["out"]),
            ("t >&1x", &["t"], &["1x"]),
            ("t >&-x", &["t"], &["-x"]),
        ] {
            let read = command(line);
            assert_eq!((read.words, read.redirects), (words.iter().map(|w| w.to_string()).collect(), redirects.iter().map(|r| r.to_string()).collect()), "{line}");
        }
    }

    /// 行き先に書いたコマンドも、コマンドとして読む。
    #[test]
    fn commands_in_redirects() {
        for line in ["t >&$(a b)", "t >&`a b`", "t > $(a b)", "t > >(a b)"] {
            assert_eq!(words(line), [vec!["t"], vec!["a", "b"]], "{line}");
        }
    }
}

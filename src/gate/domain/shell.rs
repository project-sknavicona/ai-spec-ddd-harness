//! Bash のコマンドの文字列を、字句に分ける。
//! 文字列の一部だけを探すと、引用符の中に書いた語まで拒否するので、コマンドごとの語に分けてから調べる。
//! 変数・別名・`bash -c` の中身などは読まない。読めない書き込みは、実行の後の検査で見つける。
//!
//! ヒアドキュメントの本文は、コマンド全体が単純な形のときだけ読み飛ばす（REQ-0017-19-HEREDOC）。
//! bash は本文をいろいろな書き方で実行できるので、確かめられる形だけを読み飛ばし、ほかは本文も読む。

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
    let mut lexed = Reader::run(line, true);
    if lexed.seen_heredoc && lexed.is_simple() {
        return lexed.commands;
    }
    let substitutions = std::mem::take(&mut lexed.substitutions);
    let mut commands = Reader::run(line, false).commands;
    // eval は引数をコマンドとして実行するので、二重引用符の中のヒアドキュメントも読む
    let evaluated: Vec<String> = commands.iter().filter(|c| c.words.first().is_some_and(|w| w == "eval")).map(|c| c.words[1..].join(" ")).filter(|a| a.contains("<<")).collect();
    commands.extend(evaluated.iter().flat_map(|inner| read_commands(inner)));
    // 本文の引用符に関係なく、引用符の無い区切りの本文の置き換えは、シェルが実行する
    commands.extend(substitutions.iter().flat_map(|inner| read_commands(inner)));
    commands
}

/// ヒアドキュメント 1 つ。
struct Heredoc {
    delimiter: Vec<u8>,
    quoted: bool,
    strips_tabs: bool,
    /// 受け取るコマンドの、commands の中の位置
    owner: usize,
}

struct Reader<'a> {
    rest: &'a [u8],
    /// 読みかけの語。`''` のような空の語も語なので、語の外（None）と区別する
    word: Option<Vec<u8>>,
    /// 次の語が `>` の行き先か。`>& $(…)` の中のコマンドを行き先と読まないよう、区切りで終わる
    redirecting: bool,
    current: ShellCommand,
    commands: Vec<ShellCommand>,
    /// ヒアドキュメントの本文を、コマンドと分けて読むか
    splits_bodies: bool,
    seen_heredoc: bool,
    /// 本文を読み飛ばせない書き方があったか
    complex: bool,
    pending: Vec<Heredoc>,
    owners: Vec<usize>,
    /// 今のコマンドが、`|` で前のコマンドの出力を受けるか
    piped: bool,
    /// commands と同じ順の、piped
    pipes: Vec<bool>,
    /// 今のコマンドがヒアドキュメントを受け取るか
    receives: bool,
    /// 引用符の無い区切りの本文にある `$( )` とバッククォートの中
    substitutions: Vec<String>,
}

impl<'a> Reader<'a> {
    fn run(line: &'a str, splits_bodies: bool) -> Reader<'a> {
        let mut reader = Reader {
            rest: line.as_bytes(),
            word: None,
            redirecting: false,
            current: ShellCommand::default(),
            commands: vec![],
            splits_bodies,
            seen_heredoc: false,
            complex: false,
            pending: vec![],
            owners: vec![],
            piped: false,
            pipes: vec![],
            receives: false,
            substitutions: vec![],
        };
        while let Some(byte) = reader.take() {
            reader.read(byte);
        }
        reader.end_command();
        reader
    }

    /// 本文を読み飛ばしてよい、単純な形か（本文の確かめは、読みながら済ませる）。
    fn is_simple(&self) -> bool {
        !self.complex
            && self.pending.is_empty()
            && self.commands.iter().zip(&self.pipes).all(|(command, piped)| is_allowed(&command.words, *piped))
            && self.owners.iter().all(|&owner| self.commands.get(owner).is_some_and(|command| receives_body(&command.words)))
    }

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
            b'\\' => {
                self.complex |= self.rest.first() == Some(&b'\n');
                self.escaped();
            }
            b'\'' => self.single_quoted(),
            b'"' => self.double_quoted(),
            b' ' | b'\t' => self.end_word(),
            b'<' => self.input(),
            b'\n' => {
                self.end_command();
                self.read_bodies();
            }
            b'|' => {
                self.end_command();
                if !self.skip(b'|') {
                    let _ = self.skip(b'&');
                    self.piped = true;
                }
            }
            b';' | b'&' => {
                self.end_command();
                self.piped = false;
                let _ = self.skip(b'&');
            }
            b'(' | b')' | b'`' => {
                self.complex = true;
                self.end_command();
            }
            b'$' if self.skip(b'(') => {
                self.complex = true;
                self.end_command();
            }
            // `$$` はプロセス番号。続く引用符を `$'…'` と読まない
            b'$' if self.skip(b'$') => self.word().extend_from_slice(b"$$"),
            b'$' if self.skip(b'\'') => self.ansi_quoted(),
            b'$' if matches!(self.rest.first(), Some(b'{' | b'[')) => {
                self.complex = true;
                self.word().push(byte);
            }
            b'#' if self.word.is_none() => {
                self.complex = true;
                self.word().push(byte);
            }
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
                b'\\' => {
                    // 行の続きは、bash が取り除くので `$` と `(` がつながる
                    self.complex |= self.rest.first() == Some(&b'\n');
                    self.escaped();
                }
                b'`' => {
                    self.complex = true;
                    self.word().push(byte);
                }
                b'$' => {
                    self.complex |= matches!(self.rest.first(), Some(b'(' | b'{' | b'['));
                    self.word().push(byte);
                }
                _ => self.word().push(byte),
            }
        }
    }

    /// `$'…'`。`\'` では閉じない。
    fn ansi_quoted(&mut self) {
        self.complex = true;
        self.word();
        while let Some(byte) = self.take() {
            match byte {
                b'\'' => return,
                b'\\' => self.escaped(),
                _ => self.word().push(byte),
            }
        }
    }

    /// `<`。`<<` はヒアドキュメント、`<<<` は語を渡すだけ。
    fn input(&mut self) {
        self.end_word();
        if self.skip(b'<') && !self.skip(b'<') && self.splits_bodies {
            self.heredoc();
        }
    }

    fn heredoc(&mut self) {
        self.seen_heredoc = true;
        let strips_tabs = self.skip(b'-');
        while self.skip(b' ') || self.skip(b'\t') {}
        let length = self.rest.iter().position(|b| b" \t\n;&|<>()".contains(b)).unwrap_or(self.rest.len());
        let (written, rest) = self.rest.split_at(length);
        self.rest = rest;
        let (delimiter, quoted) = match written {
            [b'\'', inner @ .., b'\''] | [b'"', inner @ .., b'"'] | [b'\\', inner @ ..] => (inner, true),
            _ => (written, false),
        };
        if delimiter.is_empty() || !delimiter.iter().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(b)) {
            self.complex = true;
            return;
        }
        self.receives = true;
        self.pending.push(Heredoc { delimiter: delimiter.to_vec(), quoted, strips_tabs, owner: self.commands.len() });
    }

    /// 行の終わりで、待っているヒアドキュメントの本文を順に読む。区切りの行が無ければ、単純な形ではない。
    fn read_bodies(&mut self) {
        for heredoc in std::mem::take(&mut self.pending) {
            let mut body = vec![];
            let mut closed = false;
            while !self.rest.is_empty() && !closed {
                let end = self.rest.iter().position(|b| *b == b'\n');
                let line = &self.rest[..end.unwrap_or(self.rest.len())];
                self.rest = &self.rest[end.map_or(self.rest.len(), |at| at + 1)..];
                let tabs = if heredoc.strips_tabs { line.iter().take_while(|b| **b == b'\t').count() } else { 0 };
                closed = line[tabs..] == heredoc.delimiter[..];
                if !closed {
                    body.push(String::from_utf8_lossy(line).into_owned());
                }
            }
            self.complex |= !closed;
            self.owners.push(heredoc.owner);
            if !heredoc.quoted {
                let continued = body.iter().any(|line| line.ends_with('\\'));
                let body = body.join("\n");
                self.complex |= continued || body.contains("$(") || body.contains("${") || body.contains('`');
                self.substitutions.extend(substitutions(&body));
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
        if std::mem::take(&mut self.receives) || command != ShellCommand::default() {
            self.commands.push(command);
            self.pipes.push(std::mem::take(&mut self.piped));
        }
    }
}

/// 本文を読み飛ばすコマンド全体に書けるコマンドか。piped なら、前のコマンドの出力を受ける。
fn is_allowed(words: &[String], piped: bool) -> bool {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if piped {
        return matches!(words.first(), Some(&("cat" | "tee")));
    }
    matches!(
        words.as_slice(),
        ["cat" | "tee" | "cd" | "mkdir" | "echo", ..]
            | ["git", "add" | "commit" | "status" | "diff" | "log" | "push", ..]
            | ["gh", "pr" | "issue", ..]
            | ["python" | "python3"]
            | ["python" | "python3", "-"]
    )
}

/// ヒアドキュメントの本文を受け取ってよいコマンドか。
fn receives_body(words: &[String]) -> bool {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    matches!(words.as_slice(), ["cat" | "tee" | "python" | "python3", ..] | ["git", "commit", ..] | ["gh", "pr" | "issue", ..])
}

/// 本文の `$( )` とバッククォートの中。引用符は見ない。
/// `$(` は、閉じ括弧を数え違えて早く切らないように、本文の終わりまでを渡す。
fn substitutions(body: &str) -> Vec<String> {
    let body = body.replace("\\\n", "").replace("\\`", "");
    let mut found: Vec<String> = body.split('`').skip(1).step_by(2).map(String::from).collect();
    found.extend(body.match_indices("$(").map(|(at, _)| body[at + 2..].to_string()));
    found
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

    #[test]
    fn heredoc_bodies() {
        let skipped = |line: &str| words(line).iter().all(|command| !command.contains(&"rm".to_string()));
        for line in [
            "cat > x <<'E'\nrm a\nE",
            "cat <<-'E' | tee x\n\trm a\n\tE",
            "cat <<A <<\\B\nrm a\nA\nrm b\nB",
            "git commit -F - <<\"E\"\nrm a\nE\n",
        ] {
            assert!(skipped(line), "{line}");
        }
        for line in [
            "bash <<'E'\nrm a\nE",
            "cat <<'E' | bash\nrm a\nE",
            "cat <<'E' | git x\nrm a\nE",
            "git -c a=b commit -F - <<'E'\nrm a\nE",
            "echo <<'E'\nrm a\nE",
            "cat <<E\n${x}\nrm a\nE",
            "cat <<E\nx\\\n\nrm a\nE",
            "cat <<'E'\nrm a",
            "X=1 cat <<'E'\nrm a\nE",
            "cat <<'E'; echo \"\nE\n\"; rm a",
        ] {
            assert!(!skipped(line), "{line}");
        }
        // 二重引用符の中の置き換えは、今までどおり読まない（本文に " が無ければ、本文も読まない）
        assert!(skipped("git commit -m \"$(cat <<'E'\nrm a\nE\n)\""));
        // 引用符の外の $'…' は \' で閉じない
        assert_eq!(words("echo $'\\''; rm a"), [vec!["echo", "'"], vec!["rm", "a"]]);
    }

    /// 行き先に書いたコマンドも、コマンドとして読む。
    #[test]
    fn commands_in_redirects() {
        for line in ["t >&$(a b)", "t >&`a b`", "t > $(a b)", "t > >(a b)"] {
            assert_eq!(words(line), [vec!["t"], vec!["a", "b"]], "{line}");
        }
    }
}

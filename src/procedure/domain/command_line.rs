//! コードの書式の 1 行から、sdh の呼び出しを読み取る。
//! シェルの書き方のほかに、使い方の表記（`[--名前 <値>]`・`[list|tree]`）も読む。

/// 次の語をサブコマンドとして読むコマンド。
const WITH_SUBCOMMAND: [&str; 7] = ["story", "visual", "external", "env", "ci", "hook", "new"];

/// sdh の呼び出し 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    pub command: String,
    /// 使い方の表記で `[list|tree]` のように並べてあれば、そのすべて。
    pub subcommands: Vec<String>,
    /// `-` を除いた名前。`--` より右と、`$( )` の中のものは入らない。
    pub options: Vec<String>,
}

impl Invocation {
    /// コマンドとサブコマンドを続けた名前。
    pub fn name(&self) -> String {
        match self.subcommands.as_slice() {
            [one] => format!("{} {one}", self.command),
            _ => self.command.clone(),
        }
    }
}

/// 行の中の sdh の呼び出しを、書いてある順に返す。
pub fn invocations(line: &str) -> Vec<Invocation> {
    let mut commands = vec![];
    split(&line.chars().collect::<Vec<_>>(), &mut commands);
    commands.iter().filter_map(|words| invocation(words)).collect()
}

/// 語 1 つ。引用符・`<値>`・`$( )` を含む語は、内容を読まない。
#[derive(Debug, Default)]
struct Word {
    text: String,
    opaque: bool,
}

impl Word {
    /// 使い方の表記の `|` で分けた、それぞれの名前。
    fn alternatives(&self) -> impl Iterator<Item = &str> {
        self.text.split('|')
    }
}

fn invocation(words: &[Word]) -> Option<Invocation> {
    let (program, rest) = words.split_first()?;
    let (first, rest) = rest.split_first()?;
    if program.opaque || program.text != "sdh" || first.opaque {
        return None;
    }
    let command = match first.text.as_str() {
        "--version" => "version".to_string(),
        "-h" | "--help" => "help".to_string(),
        option if option_name(option).is_some() => option.to_string(),
        word => name(word)?.to_string(),
    };
    let subcommands = match rest.first() {
        Some(w) if !w.opaque && WITH_SUBCOMMAND.contains(&command.as_str()) => w.alternatives().filter_map(name).map(Into::into).collect(),
        _ => vec![],
    };
    let own = rest.iter().take_while(|w| w.opaque || w.text != "--");
    let options = own.flat_map(Word::alternatives).filter_map(option_name).map(Into::into).collect();
    Some(Invocation { command, subcommands, options })
}

/// 英字で始まる名前。`<` や数字で始まる語と、日本語の文は名前ではない。
fn name(word: &str) -> Option<&str> {
    word.starts_with(|c: char| c.is_ascii_alphabetic()).then(|| leading_name(word))
}

/// `-名前`・`--名前`・`--名前=値` の名前。
fn option_name(word: &str) -> Option<&str> {
    let body = word.strip_prefix('-')?;
    let body = body.strip_prefix('-').unwrap_or(body);
    body.starts_with(|c: char| c.is_ascii_alphanumeric()).then(|| leading_name(body))
}

fn leading_name(s: &str) -> &str {
    let end = s.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or(s.len());
    &s[..end]
}

/// 1 行を、`;`・`&&`・`|`・`( )` で区切ったコマンドの語に分ける。
fn split(line: &[char], out: &mut Vec<Vec<Word>>) {
    let mut words: Vec<Word> = vec![];
    let mut word: Option<Word> = None;
    // 使い方の表記の [ ] の中の | は、区切りではなく「どれか」を表す
    let mut brackets = 0;
    let mut i = 0;
    while i < line.len() {
        let c = line[i];
        match c {
            _ if c.is_whitespace() => words.extend(word.take()),
            '#' if word.is_none() => break,
            '[' | ']' => {
                words.extend(word.take());
                brackets = if c == '[' { brackets + 1 } else { 0.max(brackets - 1) };
            }
            '\'' | '"' => {
                word.get_or_insert_default().opaque = true;
                i = quote_end(line, i);
            }
            '\\' => {
                i += 1;
                word.get_or_insert_default().text.extend(line.get(i));
            }
            '$' if line.get(i + 1) == Some(&'(') => {
                let end = paren_end(line, i + 1);
                split(&line[i + 2..end], out);
                word.get_or_insert_default().opaque = true;
                i = end;
            }
            '<' if placeholder_end(line, i).is_some() => {
                // --名前=<値> は、名前を読めるように残す
                let w = word.get_or_insert_default();
                w.opaque |= w.text.is_empty();
                i = placeholder_end(line, i).unwrap_or(i);
            }
            '|' if brackets > 0 => word.get_or_insert_default().text.push(c),
            '&' if i > 0 && line[i - 1] == '>' => word.get_or_insert_default().text.push(c),
            ';' | '&' | '|' | '(' | ')' => {
                words.extend(word.take());
                out.push(std::mem::take(&mut words));
                brackets = 0;
            }
            _ => word.get_or_insert_default().text.push(c),
        }
        i += 1;
    }
    words.extend(word);
    out.push(words);
}

/// 閉じる引用符の位置。閉じていなければ行の終わり。
fn quote_end(line: &[char], start: usize) -> usize {
    let mut i = start + 1;
    while i < line.len() && line[i] != line[start] {
        i += if line[i] == '\\' && line[start] == '"' { 2 } else { 1 };
    }
    i.min(line.len())
}

/// 対応する `)` の位置。閉じていなければ行の終わり。
fn paren_end(line: &[char], start: usize) -> usize {
    let mut depth = 0;
    let mut i = start;
    while i < line.len() {
        match line[i] {
            '(' => depth += 1,
            ')' if depth == 1 => return i,
            ')' => depth -= 1,
            '\'' | '"' => i = quote_end(line, i),
            _ => {}
        }
        i += 1;
    }
    line.len()
}

/// `<値>` の `>` の位置。リダイレクト（`< ファイル`）なら None。
fn placeholder_end(line: &[char], start: usize) -> Option<usize> {
    let next = line.get(start + 1)?;
    if next.is_whitespace() || matches!(next, '<' | '(' | '>') {
        return None;
    }
    line[start..].iter().position(|c| *c == '>').map(|n| start + n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Vec<(String, Vec<String>)> {
        invocations(line).into_iter().map(|i| (i.name(), i.options)).collect()
    }

    fn one(name: &str, options: &[&str]) -> Vec<(String, Vec<String>)> {
        vec![(name.into(), options.iter().map(|o| o.to_string()).collect())]
    }

    #[test]
    fn finds_sdh_after_separators() {
        assert_eq!(read("cd x && sdh visual plan; sdh status | (sdh why)").len(), 3);
        assert_eq!(read("x=$(sdh impact --basis a) y"), one("impact", &["basis"]));
        assert!(read("echo sdh check").is_empty());
        assert!(read("# sdh chek").is_empty());
        assert!(read("sdh").is_empty());
        assert!(read("sdh は検査する").is_empty());
    }

    #[test]
    fn reads_usage_notation() {
        assert_eq!(read("sdh accept --law <法則> [--until <日付>]"), one("accept", &["law", "until"]));
        assert_eq!(read("sdh explain [--stop|--kana] [--out=<場所>] # --x"), one("explain", &["stop", "kana", "out"]));
        let story = &invocations("sdh story [list|tree [<STORY-…>]] [--format text|mermaid] [--depth <n>]")[0];
        assert_eq!((story.subcommands.len(), story.options.len()), (2, 2));
        assert_eq!(read("sdh new <種類> --as x"), one("new", &["as"]));
    }

    #[test]
    fn other_programs_and_values_are_not_options() {
        assert_eq!(read("sdh attest --junit a.xml -- go test --race"), one("attest", &["junit"]));
        assert_eq!(read("sdh check --today \"$(date -u)\" 2>&1 | tee -a log"), one("check", &["today"]));
        assert_eq!(read("sdh check --today $(date -u) < in.txt"), one("check", &["today"]));
        assert_eq!(read("sdh why --at 'x --y'"), one("why", &["at"]));
    }

    #[test]
    fn version_and_help_options_are_commands() {
        assert_eq!(read("sdh --version"), one("version", &[]));
        assert_eq!(read("sdh --help"), one("help", &[]));
        assert_eq!(read("sdh --root . check"), one("--root", &[]));
    }
}

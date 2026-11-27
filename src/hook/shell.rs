//! シェルのコマンドの文字列を字句に分ける。

/// シェルの 1 つの単純なコマンド（語の列と、書き込みの行き先）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Command {
    pub args: Vec<String>,
    /// > ・>> の行き先
    pub redirects: Vec<String>,
}

/// シェルのコマンドの文字列を、単純なコマンドの列に分ける。
/// 引用符（' と "）・逆スラッシュ・区切り（; & | && || 改行）・括弧・書き込み（> >>）を扱う。
/// 語が含まれるかどうか（部分一致）で判定すると、grep -v "sdh approve" のような読むだけのコマンドまで止めてしまうため、字句に分けてから判定する。
pub fn split(s: &str) -> Vec<Command> {
    struct St {
        out: Vec<Command>,
        cur: Command,
        word: Vec<u8>,
        in_word: bool,
        redirect_next: bool,
    }
    impl St {
        fn flush_word(&mut self) {
            if !self.in_word {
                return;
            }
            let w = String::from_utf8_lossy(&self.word).into_owned();
            if self.redirect_next {
                self.cur.redirects.push(w);
                self.redirect_next = false;
            } else {
                self.cur.args.push(w);
            }
            self.word.clear();
            self.in_word = false;
        }
        fn flush_cmd(&mut self) {
            self.flush_word();
            let c = std::mem::take(&mut self.cur);
            if !c.args.is_empty() || !c.redirects.is_empty() {
                self.out.push(c);
            }
        }
    }
    let b = s.as_bytes();
    let n = b.len();
    let mut st = St { out: vec![], cur: Command::default(), word: vec![], in_word: false, redirect_next: false };
    let mut i = 0;
    while i < n {
        let c = b[i];
        match c {
            b'\\' if i + 1 < n => {
                st.word.push(b[i + 1]);
                st.in_word = true;
                i += 1;
            }
            b'\'' => {
                let j = b[i + 1..].iter().position(|&x| x == b'\'').unwrap_or(n - i - 1);
                st.word.extend_from_slice(&b[i + 1..i + 1 + j]);
                st.in_word = true;
                i += j + 1;
            }
            b'"' => {
                let mut j = i + 1;
                while j < n && b[j] != b'"' {
                    if b[j] == b'\\' && j + 1 < n {
                        j += 1;
                    }
                    st.word.push(b[j]);
                    j += 1;
                }
                st.in_word = true;
                i = j;
            }
            b' ' | b'\t' => st.flush_word(),
            b';' | b'\n' | b'&' | b'|' | b'(' | b')' | b'`' => st.flush_cmd(),
            b'$' if i + 1 < n && b[i + 1] == b'(' => {
                st.flush_cmd();
                i += 1;
            }
            b'>' => {
                st.flush_word();
                if i + 1 < n && b[i + 1] == b'>' {
                    i += 1;
                }
                if i + 1 < n && b[i + 1] == b'&' {
                    // >&2 など
                    i += 2;
                    continue;
                }
                st.redirect_next = true;
            }
            b'<' => st.flush_word(),
            _ => {
                // 2> の 2 のような、書き込みの前の番号は語に含めない
                if !(c.is_ascii_digit() && !st.in_word && i + 1 < n && b[i + 1] == b'>') {
                    st.word.push(c);
                    st.in_word = true;
                }
            }
        }
        i += 1;
    }
    st.flush_cmd();
    st.out
}

/// コマンドが書き換えると、語の上から分かるファイル（またはフォルダー）を返す。
/// 書き込みの行き先（> >>）に加えて、よく使う書き換えのコマンドの引数を見る。
/// すべては分からない（python -c などで書くもの）ので、実行の後の確かめ（bash_written）と組み合わせる。
pub fn write_targets(c: &Command) -> Vec<String> {
    let mut out = c.redirects.clone();
    let Some(first) = c.args.first() else { return out };
    let name = first.rsplit('/').next().unwrap_or(first);
    let mut plain: Vec<String> = vec![]; // - で始まらない引数
    let mut in_place = false;
    let mut has_script_flag = false;
    for a in &c.args[1..] {
        if a == "-i" || (a.starts_with("-i") && name != "cp" && name != "mv") || a == "--in-place" || a.starts_with("--in-place=") {
            in_place = true;
        } else if matches!(a.as_str(), "-e" | "-f" | "--expression" | "--file") {
            has_script_flag = true;
        } else if a.starts_with("of=") && name == "dd" {
            out.push(a["of=".len()..].to_string());
        } else if a.starts_with('-') {
        } else {
            plain.push(a.clone());
        }
    }
    match name {
        "tee" | "touch" | "truncate" | "rm" | "rmdir" | "mkdir" | "unlink" | "shred" => out.extend(plain),
        "cp" | "mv" | "install" | "ln" | "rsync" => {
            if plain.len() >= 2 {
                out.push(plain[plain.len() - 1].clone());
            }
            if name == "mv" && plain.len() >= 2 {
                out.extend(plain[..plain.len() - 1].iter().cloned()); // 元の場所からも消える
            }
        }
        "sed" | "perl" | "ruby" if in_place => {
            if !has_script_flag && !plain.is_empty() {
                plain.remove(0); // 最初の引数は、書き換えの式
            }
            out.extend(plain);
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_like_go() {
        let cases: &[(&str, &[&[&str]])] = &[
            ("sdh approve model", &[&["sdh", "approve", "model"]]),
            (r#"grep -v "sdh approve" log.txt"#, &[&["grep", "-v", "sdh approve", "log.txt"]]),
            ("go test ./... && ./bin/sdh examine field", &[&["go", "test", "./..."], &["./bin/sdh", "examine", "field"]]),
            ("echo 'a;b' | sdh check", &[&["echo", "a;b"], &["sdh", "check"]]),
            ("x=$(sdh accept --law A)", &[&["x="], &["sdh", "accept", "--law", "A"]]),
            (r#"echo "日本\"語" \あ"#, &[&["echo", "日本\"語", "あ"]]),
        ];
        for (input, want) in cases {
            let got: Vec<Vec<String>> = split(input).into_iter().map(|c| c.args).collect();
            let want: Vec<Vec<String>> = want.iter().map(|w| w.iter().map(|s| s.to_string()).collect()).collect();
            assert_eq!(got, want, "{input}");
        }
        let r = split("echo x > spec/approvals/model.yaml 2>/dev/null");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].redirects, vec!["spec/approvals/model.yaml", "/dev/null"]);
        let r = split("go test 2>&1 >out");
        assert_eq!(r[0].args, vec!["go", "test", "1"]); // Go と同じく、>&1 の 1 は語に残る
        assert_eq!(r[0].redirects, vec!["out"]);
    }
}

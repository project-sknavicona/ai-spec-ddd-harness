//! Rust のソースから、パスの参照・メソッドの呼び出し・宣言を集める。コードの構成の検査に使う。
//! コメントと文字列の中は読まない。コンパイラーではないので、マクロが作るコードと、変数の型は分からない。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sdh::foundation::infrastructure::files;

/// ソースの語 1 つ（名前・数・記号）。文字列と文字は、内容を除いて `""` にする。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub text: String,
    pub line: usize,
}

/// パスの参照 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// use の取り込みと別名を戻した、完全なパス（例 `crate::foundation::domain::json`、`std::fs::read`）。
    pub path: String,
    pub line: usize,
    /// 式の中で、呼び出している（右に `(` がある）か。
    pub called: bool,
}

impl Reference {
    /// パスが prefix そのものか、その中のものか。
    pub fn is_in(&self, prefix: &str) -> bool {
        self.path.strip_prefix(prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
    }
}

/// 読んだソース 1 つ。
pub struct Source {
    /// リポジトリからの相対パス。
    pub path: String,
    pub tokens: Vec<Token>,
    module: Vec<String>,
}

impl Source {
    /// ソースの文字列を読む。path から、`super` と `self` の指すモジュールを決める。
    pub fn parse(path: &str, text: &str) -> Source {
        Source { path: path.into(), tokens: tokenize(text), module: module_of(path) }
    }

    /// `#[cfg(test)]` の付いた宣言を除いたもの。
    pub fn without_tests(&self) -> Source {
        Source { path: self.path.clone(), tokens: split_tests(&self.tokens).0, module: self.module.clone() }
    }

    /// すべてのパスの参照。use は、取り込む名前ごとに 1 つになる。
    pub fn references(&self) -> Vec<Reference> {
        let mut scan = Scan { tokens: &self.tokens, pos: 0, out: vec![], scopes: vec![Scope { module: self.module.clone(), imports: BTreeMap::new(), depth: 0 }] };
        scan.run();
        scan.out
    }

    /// `.名前(` の形のメソッドの呼び出し。
    pub fn method_calls(&self) -> Vec<(&str, usize)> {
        let called = |w: &&[Token]| w[0].text == "." && matches!(w[2].text.as_str(), "(" | "::");
        self.tokens.windows(3).filter(called).map(|w| (w[1].text.as_str(), w[1].line)).collect()
    }

    /// 語の並びが現れる行。
    pub fn lines_of(&self, words: &[&str]) -> Vec<usize> {
        self.tokens.windows(words.len()).filter(|w| w.iter().zip(words).all(|(t, x)| t.text == *x)).map(|w| w[0].line).collect()
    }

    /// 再公開（`pub use`。`pub(crate) use` などの範囲を絞ったものも含む）のある行。
    pub fn reexports(&self) -> Vec<usize> {
        let t = &self.tokens;
        let is = |i: usize, s: &str| t.get(i).is_some_and(|x| x.text == s);
        (0..t.len())
            .filter(|&i| is(i, "pub"))
            .filter(|&i| {
                let after = if is(i + 1, "(") { (i + 2..t.len()).find(|&j| is(j, ")")).map_or(t.len(), |j| j + 1) } else { i + 1 };
                is(after, "use")
            })
            .map(|i| t[i].line)
            .collect()
    }
}

/// dir（リポジトリからの相対パス）の下の .rs のファイル。無いフォルダーなら空。
pub fn rust_files(root: &Path, dir: &str) -> Vec<Source> {
    files::walk(&files::join(root, dir), &|_| false)
        .into_iter()
        .filter(|f| f.ends_with(".rs"))
        .map(|f| {
            let path = format!("{dir}/{f}");
            let text = std::fs::read_to_string(files::join(root, &path)).unwrap_or_else(|e| panic!("{path}: {e}"));
            Source::parse(&path, &text)
        })
        .collect()
}

/// [`rust_files`] から、テストのコード（`#[cfg(test)]` の宣言と、`#[cfg(test)] mod x;` の指すファイル）を除いたもの。
pub fn product_files(root: &Path, dir: &str) -> Vec<Source> {
    let all = rust_files(root, dir);
    let test_modules: BTreeSet<Vec<String>> = all
        .iter()
        .flat_map(|s| split_tests(&s.tokens).1.into_iter().map(|name| [s.module.clone(), vec![name]].concat()))
        .collect();
    let in_test = |s: &Source| (1..=s.module.len()).any(|n| test_modules.contains(&s.module[..n]));
    all.iter().filter(|s| !in_test(s)).map(Source::without_tests).collect()
}

/// `src/a/b.rs` の指すモジュール（`crate`・`a`・`b`）。
fn module_of(path: &str) -> Vec<String> {
    let inner = path.strip_prefix("src/").unwrap_or(path).trim_end_matches(".rs");
    let mut out = vec!["crate".to_string()];
    out.extend(inner.split('/').filter(|p| !matches!(*p, "mod" | "lib" | "main")).map(str::to_string));
    out
}

/// `#[cfg(test)]` の付いた宣言を除いた語と、その宣言のうち `mod x;` の名前。
fn split_tests(tokens: &[Token]) -> (Vec<Token>, Vec<String>) {
    let is = |i: usize, s: &str| tokens.get(i).is_some_and(|t| t.text == s);
    let (mut kept, mut modules) = (vec![], vec![]);
    let mut i = 0;
    while i < tokens.len() {
        let marked = ["#", "[", "cfg", "(", "test", ")", "]"].iter().enumerate().all(|(n, s)| is(i + n, s));
        if !marked {
            kept.push(tokens[i].clone());
            i += 1;
            continue;
        }
        i += 7;
        while is(i, "#") {
            i = close_of(tokens, i + 1) + 1;
        }
        // 宣言の終わり：かっこの外の ; か、{ } の閉じる所
        let start = i;
        while i < tokens.len() && !is(i, ";") && !is(i, "{") {
            i = if is(i, "(") || is(i, "[") { close_of(tokens, i) + 1 } else { i + 1 };
        }
        if is(i, ";")
            && let Some(m) = (start..i).find(|&j| is(j, "mod"))
        {
            modules.push(tokens[m + 1].text.clone());
        }
        i = if is(i, "{") { close_of(tokens, i) + 1 } else { i + 1 };
    }
    (kept, modules)
}

/// open にあるかっこに対応する、閉じるかっこの位置。
fn close_of(tokens: &[Token], open: usize) -> usize {
    let mut depth = 0;
    for (i, t) in tokens.iter().enumerate().skip(open) {
        match t.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    tokens.len()
}

/// モジュール 1 つの範囲。
struct Scope {
    module: Vec<String>,
    /// use で取り込んだ名前と、完全なパス。
    imports: BTreeMap<String, String>,
    /// この範囲を開いた { の深さ。
    depth: usize,
}

struct Scan<'a> {
    tokens: &'a [Token],
    pos: usize,
    out: Vec<Reference>,
    scopes: Vec<Scope>,
}

impl Scan<'_> {
    fn at(&self, i: usize) -> &str {
        self.tokens.get(i).map_or("", |t| &t.text)
    }

    fn scope(&mut self) -> &mut Scope {
        self.scopes.last_mut().expect("ファイルの範囲は残る")
    }

    fn run(&mut self) {
        self.collect_imports();
        let mut depth = 0;
        self.pos = 0;
        while self.pos < self.tokens.len() {
            match self.at(self.pos) {
                "use" => {
                    let line = self.tokens[self.pos].line;
                    for (path, _) in self.use_items() {
                        self.out.push(Reference { path, line, called: false });
                    }
                    continue;
                }
                "mod" if self.at(self.pos + 2) == "{" => {
                    depth += 1;
                    let mut module = self.scope().module.clone();
                    module.push(self.at(self.pos + 1).to_string());
                    self.scopes.push(Scope { module, imports: BTreeMap::new(), depth });
                    self.pos += 3;
                    self.collect_imports();
                    continue;
                }
                "{" => depth += 1,
                "}" => {
                    if self.scopes.len() > 1 && self.scope().depth == depth {
                        self.scopes.pop();
                    }
                    depth = depth.saturating_sub(1);
                }
                t if is_name(t) && self.pos.checked_sub(1).is_none_or(|p| !matches!(self.at(p), "." | "::")) => {
                    self.expression_path();
                    continue;
                }
                _ => {}
            }
            self.pos += 1;
        }
    }

    /// 今の位置から、このモジュールの中の use を先に集める（使う行より後ろに書いた use も効くため）。
    fn collect_imports(&mut self) {
        let start = self.pos;
        let mut depth = 0i32;
        while self.pos < self.tokens.len() && depth >= 0 {
            match self.at(self.pos) {
                "use" => {
                    for (path, name) in self.use_items() {
                        self.scope().imports.insert(name, path);
                    }
                    continue;
                }
                "mod" if self.at(self.pos + 2) == "{" => self.pos = close_of(self.tokens, self.pos + 2),
                "{" => depth += 1,
                "}" => depth -= 1,
                _ => {}
            }
            self.pos += 1;
        }
        self.pos = start;
    }

    /// `use` から `;` までを読み、取り込む完全なパスと、使うときの名前を返す。
    fn use_items(&mut self) -> Vec<(String, String)> {
        self.pos += 1;
        let mut out = vec![];
        self.use_tree(&[], &mut out);
        while !matches!(self.at(self.pos), ";" | "") {
            self.pos += 1;
        }
        out.into_iter().map(|(path, name)| (self.resolve(&path), name)).collect()
    }

    fn use_tree(&mut self, prefix: &[String], out: &mut Vec<(Vec<String>, String)>) {
        let mut path = prefix.to_vec();
        loop {
            match self.at(self.pos).to_string().as_str() {
                "::" => self.pos += 1,
                "{" => {
                    self.pos += 1;
                    while !matches!(self.at(self.pos), "}" | "") {
                        self.use_tree(&path, out);
                        if self.at(self.pos) == "," {
                            self.pos += 1;
                        }
                    }
                    self.pos += 1;
                    return;
                }
                "*" => {
                    self.pos += 1;
                    out.push((path, "*".into()));
                    return;
                }
                // {self, …} の self は、かっこの左のパスそのもの
                "self" if !path.is_empty() => self.pos += 1,
                t if is_name(t) && t != "as" => {
                    path.push(t.to_string());
                    self.pos += 1;
                }
                _ => break,
            }
        }
        let mut name = path.last().cloned().unwrap_or_default();
        if self.at(self.pos) == "as" {
            name = self.at(self.pos + 1).to_string();
            self.pos += 2;
        }
        // 読めない語で止まっても、先へ進む
        if path.len() == prefix.len() && !matches!(self.at(self.pos), "," | "}" | ";") {
            self.pos += 1;
        }
        if !path.is_empty() {
            out.push((path, name));
        }
    }

    fn expression_path(&mut self) {
        let line = self.tokens[self.pos].line;
        let mut path = vec![self.at(self.pos).to_string()];
        self.pos += 1;
        while self.at(self.pos) == "::" && is_name(self.at(self.pos + 1)) {
            path.push(self.at(self.pos + 1).to_string());
            self.pos += 2;
        }
        let imported = self.scopes.last().is_some_and(|s| s.imports.contains_key(&path[0]));
        if path.len() > 1 || imported {
            let called = self.at(self.pos) == "(" || (self.at(self.pos) == "::" && self.at(self.pos + 1) == "<");
            let path = self.resolve(&path);
            self.out.push(Reference { path, line, called });
        }
    }

    /// `self`・`super`・取り込んだ名前・クレートの名前（sdh）を、完全なパスに直す。
    fn resolve(&self, path: &[String]) -> String {
        let scope = self.scopes.last().expect("ファイルの範囲は残る");
        let mut rest = path;
        let mut base: Vec<String> = vec![];
        match path.first().map(String::as_str) {
            Some("sdh") => {
                base.push("crate".into());
                rest = &path[1..];
            }
            Some("self" | "super") => {
                base = scope.module.clone();
                while let Some(first) = rest.first().filter(|f| matches!(f.as_str(), "self" | "super")) {
                    if first == "super" {
                        base.pop();
                    }
                    rest = &rest[1..];
                }
            }
            Some(first) => {
                if let Some(full) = scope.imports.get(first) {
                    base.push(full.clone());
                    rest = &path[1..];
                }
            }
            None => {}
        }
        base.extend(rest.iter().cloned());
        base.join("::")
    }
}

fn is_name(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
}

/// 語に分ける。`::` は 1 つの語、ほかの記号は 1 文字ずつの語にする。
fn tokenize(text: &str) -> Vec<Token> {
    let c: Vec<char> = text.chars().collect();
    let at = |i: usize| c.get(i).copied().unwrap_or('\0');
    let word = |x: char| x.is_alphanumeric() || x == '_';
    let (mut out, mut i, mut line) = (vec![], 0, 1);
    while i < c.len() {
        let start = i;
        let first_line = line;
        let mut shown = None;
        if at(i).is_whitespace() {
            i += 1;
        } else if at(i) == '/' && at(i + 1) == '/' {
            while i < c.len() && at(i) != '\n' {
                i += 1;
            }
        } else if at(i) == '/' && at(i + 1) == '*' {
            let mut depth = 0;
            loop {
                match (at(i), at(i + 1)) {
                    ('/', '*') => (depth, i) = (depth + 1, i + 2),
                    ('*', '/') => (depth, i) = (depth - 1, i + 2),
                    _ => i += 1,
                }
                if depth == 0 || i >= c.len() {
                    break;
                }
            }
        } else if let Some(end) = raw_string_end(&c, i).or_else(|| quoted_end(&c, i)) {
            i = end;
            shown = Some("\"\"".to_string());
        } else if at(i) == '\'' {
            // 右の ' が無ければ、文字ではなくライフタイム
            i += 1;
            while word(at(i)) {
                i += 1;
            }
            shown = Some("'".to_string());
        } else if word(at(i)) {
            while word(at(i)) {
                i += 1;
            }
            // r#type のような名前は、名前の部分だけにする
            if i == start + 1 && at(start) == 'r' && at(i) == '#' && word(at(i + 1)) {
                i += 1;
                continue;
            }
            shown = Some(c[start..i].iter().collect());
        } else {
            i += if at(i) == ':' && at(i + 1) == ':' { 2 } else { 1 };
            shown = Some(c[start..i].iter().collect());
        }
        line += c[start..i.min(c.len())].iter().filter(|x| **x == '\n').count();
        if let Some(text) = shown {
            out.push(Token { text, line: first_line });
        }
    }
    out
}

/// i から始まる r"…"・r#"…"#・br"…" の終わりの次の位置。
fn raw_string_end(c: &[char], i: usize) -> Option<usize> {
    let mut j = i + usize::from(matches!(c.get(i), Some('b' | 'c')));
    if c.get(j) != Some(&'r') {
        return None;
    }
    j += 1;
    let hashes = c[j..].iter().take_while(|x| **x == '#').count();
    j += hashes;
    if c.get(j) != Some(&'"') {
        return None;
    }
    let closes = |k: usize| c[k] == '"' && c[k + 1..].iter().take(hashes).filter(|x| **x == '#').count() == hashes;
    (j + 1..c.len()).find(|&k| closes(k)).map(|k| k + 1 + hashes)
}

/// i から始まる "…"・b"…"・'x' の終わりの次の位置。
fn quoted_end(c: &[char], i: usize) -> Option<usize> {
    let open = i + usize::from(matches!((c.get(i), c.get(i + 1)), (Some('b' | 'c'), Some('"')) | (Some('b'), Some('\''))));
    let quote = *c.get(open)?;
    if quote == '\'' && c.get(open + 1) != Some(&'\\') {
        return (c.get(open + 2) == Some(&'\'')).then_some(open + 3);
    }
    if !matches!(quote, '"' | '\'') {
        return None;
    }
    let mut j = open + 1;
    while j < c.len() && c[j] != quote {
        j += if c[j] == '\\' { 2 } else { 1 };
    }
    Some((j + 1).min(c.len()))
}

#[test]
fn resolves_imports_aliases_and_relative_paths() {
    let text = r##"
        use std::{env, fs as files, io::{self, Write}};
        // use crate::gate;
        const S: &str = "crate::gate"; const R: &str = r#"" crate::gate"#; const C: char = '"';
        fn f<'a>(x: &'a str) { files::read(x); io::stdout(); super::super::gate::run(x); x.exists(); }
        mod inner { use super::super::late; fn g() { late::<u8>(); } }
        #[cfg(test)] mod checks { use crate::showcase; }
        #[cfg(test)] mod other;
    "##;
    let s = Source::parse("src/verdict/domain/law.rs", text);
    let paths = |s: &Source| s.references().iter().map(|r| r.path.clone()).collect::<Vec<_>>();
    assert_eq!(
        paths(&s.without_tests()),
        [
            "std::env",
            "std::fs",
            "std::io",
            "std::io::Write",
            "std::fs::read",
            "std::io::stdout",
            "crate::verdict::gate::run",
            "crate::verdict::domain::late",
            "crate::verdict::domain::late",
        ]
    );
    assert!(paths(&s).contains(&"crate::showcase".to_string()));
    assert_eq!(s.method_calls(), [("exists", 5)]);
    assert_eq!(split_tests(&s.tokens).1, ["other"]);
}

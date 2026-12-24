//! Rust のコード解析。字句解析と、項目（item）の並びだけを見る小さな構文解析で、法則に要る観測事実だけを読む。
//!
//! - 部品はファイル（TypeScript・Python と同じ）。名前は、クレートの名前から始まるモジュールのパス（例：shop::ordering::domain）。
//! - クレートの根は、ファイルから上にたどって最初の Cargo.toml で決める。src/lib.rs（無ければ src/main.rs）が根で、
//!   src/main.rs・src/bin/*.rs・tests/*.rs・benches/*.rs・examples/*.rs・build.rs は、それぞれが別のクレートの根。
//! - `mod x;` は、親のモジュールが子のファイルを組み込む宣言で、Rust では必ず書くので、依存にしない
//!   （依存にすると、lib.rs・mod.rs が必ずほかの層やコンテキストに依存することになる）。読み込む先のファイルが
//!   検査範囲に無ければ、未観測にする。
//! - 依存は、`use crate::…`・`use super::…`・`use self::…`・同じモジュールで宣言した
//!   モジュールから始まる use（via=use）、式の中の `crate::a::f()` などのパス（via=path）を、行き先のファイル
//!   （a.rs・a/mod.rs・a/b.rs のうち、いちばん長く当てはまるもの）に直して記録する。src/main.rs などからの
//!   `use <パッケージの名前>::…` は、同じパッケージの src/lib.rs のクレートとして解決する。
//!   ほかのクレート（std を含む）への use は、Python・Go の外のパッケージと同じく依存にしない。
//! - 型は、モジュールの直下の struct・enum・trait・union と type の別名（関数や impl の中のものは読まない）。
//! - テストは、`#[test]` か `#[<何か>::test]`（例：`#[tokio::test]`）の付いた関数。受入基準の ID は、関数の名前と、
//!   直前のコメント・doc コメント・属性の文字列、関数の中のコメントと文字列から集める。テストの名前は、cargo test が
//!   出す名前（クレートの根からのモジュールのパスと関数の名前を :: でつないだもの。例：tests::ac_0001_01_rounds）。
//! - `#[cfg(test)]` の付いた項目（テストのモジュールなど）と、tests/ の下のファイル、`#[cfg(test)] mod x;` で
//!   読み込むファイルはテストのコードとして、テストだけを読む（依存と型は記録しない）。
//! - コンテキストに対応していないファイルも、テストは読む（Rust はテストを同じファイルに書くため）。

use std::collections::{HashMap, HashSet};

use super::clex::{Kind, Token, decode_rune, is_digit, is_letter};
use super::typescript::{path_dir, path_join};
use super::{Emitter, Scope, Unread, ac_ids};
use crate::fact::Fact;
use crate::gojson::Value;
use crate::spec;
use crate::util::{base, join};

// ---- 字句解析 ----

/// Rust の字句解析を行う。コメント（入れ子の /* */ を含む）・文字列（生の文字列 r#"…"#、b"…"・c"…" を含む）・
/// 文字（'a'・b'a'）とライフタイム（'a）を正しく分ける。`::` は 1 語にする。
/// String は中身（逃がし文字は逃がした後の 1 文字）、Comment は // や /* の後ろの中身。
/// 字句解析（型の項目を読む fields から使う）。
pub(super) fn lex_pub(src: &str) -> Vec<Token> {
    lex(src)
}

fn lex(src: &str) -> Vec<Token> {
    let s = src.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    let mut line = 1;
    let txt = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let nl = |b: &[u8]| b.iter().filter(|&&c| c == b'\n').count();
    while i < s.len() {
        let c = s[i];
        let rest = &s[i..];
        if c == b'\n' {
            line += 1;
            i += 1;
        } else if c.is_ascii_whitespace() {
            i += 1;
        } else if rest.starts_with(b"//") {
            let end = rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len());
            out.push(Token::new(Kind::Comment, txt(&rest[2..end]), line));
            i += end;
        } else if rest.starts_with(b"/*") {
            // 入れ子のコメント
            let mut depth = 0;
            let mut j = 0;
            while j < rest.len() {
                if rest[j..].starts_with(b"/*") {
                    depth += 1;
                    j += 2;
                } else if rest[j..].starts_with(b"*/") {
                    depth -= 1;
                    j += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    j += 1;
                }
            }
            let inner_end = if depth == 0 { j - 2 } else { rest.len() };
            out.push(Token::new(Kind::Comment, txt(&rest[2..inner_end.max(2)]), line));
            line += nl(&rest[..j.min(rest.len())]);
            i += j;
        } else if let Some((pre, hashes)) = raw_string_start(rest) {
            // 生の文字列 r"…"・r#"…"#・br"…"・cr"…"
            let start = pre + hashes + 1;
            let mut close = vec![b'"'];
            close.extend(std::iter::repeat_n(b'#', hashes));
            let end = rest[start..].windows(close.len()).position(|w| w == close.as_slice()).map(|p| start + p).unwrap_or(rest.len());
            out.push(Token::new(Kind::String, txt(&rest[start..end]), line));
            let j = (end + close.len()).min(rest.len());
            line += nl(&rest[..j]);
            i += j;
        } else if c == b'"' || ((c == b'b' || c == b'c') && rest.get(1) == Some(&b'"')) {
            let start = if c == b'"' { 1 } else { 2 };
            let (text, j) = quoted(rest, start, b'"');
            out.push(Token::new(Kind::String, text, line));
            line += nl(&rest[..j]);
            i += j;
        } else if c == b'b' && rest.get(1) == Some(&b'\'') {
            let (text, j) = quoted(rest, 2, b'\'');
            out.push(Token::new(Kind::String, text, line));
            i += j;
        } else if c == b'\'' {
            // 文字か、ライフタイム（とラベル）か
            if rest.get(1) == Some(&b'\\') {
                let (text, j) = quoted(rest, 1, b'\'');
                out.push(Token::new(Kind::String, text, line));
                i += j;
            } else {
                let (r, n) = decode_rune(&rest[1..]);
                if n > 0 && rest.get(1 + n) == Some(&b'\'') && r != '\n' {
                    out.push(Token::new(Kind::String, r.to_string(), line));
                    i += 2 + n;
                } else if n > 0 && (r == '_' || is_letter(r)) {
                    let mut j = 1;
                    while j < rest.len() && is_ident_part(&rest[j..]) {
                        j += decode_rune(&rest[j..]).1;
                    }
                    out.push(Token::new(Kind::Punct, txt(&rest[..j]), line));
                    i += j;
                } else {
                    out.push(Token::new(Kind::Punct, "'", line));
                    i += 1;
                }
            }
        } else if rest.starts_with(b"r#") && rest.len() > 2 && is_ident_start(&rest[2..]) {
            // 生の識別子 r#type
            let mut j = 2;
            while j < rest.len() && is_ident_part(&rest[j..]) {
                j += decode_rune(&rest[j..]).1;
            }
            out.push(Token::new(Kind::Ident, txt(&rest[..j]), line));
            i += j;
        } else if is_ident_start(rest) {
            let mut j = 0;
            while j < rest.len() && is_ident_part(&rest[j..]) {
                j += decode_rune(&rest[j..]).1;
            }
            out.push(Token::new(Kind::Ident, txt(&rest[..j]), line));
            i += j;
        } else if c.is_ascii_digit() {
            let mut j = 0;
            while j < rest.len() && (is_ident_part(&rest[j..]) || (rest[j] == b'.' && rest.get(j + 1).is_some_and(|d| d.is_ascii_digit()))) {
                j += decode_rune(&rest[j..]).1;
            }
            out.push(Token::new(Kind::Number, txt(&rest[..j]), line));
            i += j;
        } else if rest.starts_with(b"::") {
            out.push(Token::new(Kind::Punct, "::", line));
            i += 2;
        } else {
            let (r, n) = decode_rune(rest);
            out.push(Token::new(Kind::Punct, r.to_string(), line));
            i += n.max(1);
        }
    }
    out
}

/// 生の文字列の始まりなら、接頭辞の長さと # の数を返す。
fn raw_string_start(s: &[u8]) -> Option<(usize, usize)> {
    let pre = if s.starts_with(b"br") || s.starts_with(b"cr") {
        2
    } else if s.starts_with(b"r") {
        1
    } else {
        return None;
    };
    let hashes = s[pre..].iter().take_while(|&&c| c == b'#').count();
    (s.get(pre + hashes) == Some(&b'"')).then_some((pre, hashes))
}

/// 引用符で囲んだ文字列か文字を読む（start は中身の始まり）。中身と、閉じた次の位置を返す。閉じていなければ終わりまで。
fn quoted(s: &[u8], start: usize, q: u8) -> (String, usize) {
    let mut b = vec![];
    let mut j = start;
    while j < s.len() {
        if s[j] == b'\\' && j + 1 < s.len() {
            b.push(s[j + 1]);
            j += 2;
            continue;
        }
        if s[j] == q {
            return (String::from_utf8_lossy(&b).into_owned(), j + 1);
        }
        b.push(s[j]);
        j += 1;
    }
    (String::from_utf8_lossy(&b).into_owned(), j)
}

fn is_ident_start(s: &[u8]) -> bool {
    let (r, _) = decode_rune(s);
    r == '_' || is_letter(r)
}

fn is_ident_part(s: &[u8]) -> bool {
    let (r, _) = decode_rune(s);
    r == '_' || is_letter(r) || is_digit(r)
}

// ---- 項目の読み取り ----

/// ファイルから読んだもの（行き先の解決の前）。m はクレートの中のモジュールのパスのうち、ファイルの中の入れ子の部分。
#[derive(Debug, Default)]
struct Parsed {
    /// ファイルの頭の #![cfg(test)]
    file_test: bool,
    mods: Vec<ModDecl>,
    /// ファイルの中で宣言したモジュール（mod x; と mod x { … }）。(入れ子のパス, 名前)
    declared: HashSet<(Vec<String>, String)>,
    paths: Vec<PathRef>,
    /// 型の名前と行
    types: Vec<(String, usize)>,
    tests: Vec<TestFn>,
}

#[derive(Debug)]
struct ModDecl {
    m: Vec<String>,
    name: String,
    line: usize,
    test: bool,
    path_attr: Option<String>,
}

#[derive(Debug)]
struct PathRef {
    m: Vec<String>,
    /// パスの区切り。先頭が "::" なら、外のクレートから始まる（::a::b）
    segs: Vec<String>,
    line: usize,
    via: &'static str,
    test: bool,
}

#[derive(Debug)]
struct TestFn {
    m: Vec<String>,
    name: String,
    line: usize,
    texts: Vec<String>,
}

struct Frame {
    /// モジュール（mod x { … }）なら名前
    module: Option<String>,
    test: bool,
}

#[derive(Default)]
struct Pending {
    cfg_test: bool,
    test_attr: bool,
    path_attr: Option<String>,
    texts: Vec<String>,
    mod_name: Option<String>,
}

/// 語と記号の字面。文字列などの中身が { や ; でも、括弧や区切りと取り違えないように、ほかの種類は空にする。
fn code_text(t: &Token) -> &str {
    match t.kind {
        Kind::Ident | Kind::Punct => &t.text,
        _ => "",
    }
}

fn strip_raw(s: &str) -> String {
    s.strip_prefix("r#").unwrap_or(s).to_string()
}

/// 語の列から、モジュール・use・パス・型・テストを読む。
fn parse(toks: &[Token]) -> Parsed {
    let mut p = Parsed::default();
    let code: Vec<usize> = (0..toks.len()).filter(|&i| toks[i].kind != Kind::Comment).collect();
    let c = |k: usize| -> Option<&Token> { code.get(k).map(|&i| &toks[i]) };
    let text = |k: usize| -> &str { c(k).map(code_text).unwrap_or("") };
    let mut frames: Vec<Frame> = vec![];
    let mut pend = Pending::default();
    let mut boundary_line = 0usize;
    let mut prev_orig: Option<usize> = None;
    let mut k = 0;
    while k < code.len() {
        let t = &toks[code[k]];
        let module_level = frames.iter().all(|f| f.module.is_some());
        let in_test = frames.last().is_some_and(|f| f.test) || p.file_test;
        let cur_m: Vec<String> = frames.iter().filter_map(|f| f.module.clone()).collect();
        // 前の語との間のコメント（モジュールの直下だけ、項目の前のコメントとして集める）
        if module_level {
            let from = prev_orig.map(|x| x + 1).unwrap_or(0);
            for ct in &toks[from..code[k]] {
                if ct.line != boundary_line || boundary_line == 0 {
                    pend.texts.push(ct.text.clone());
                }
            }
        }
        prev_orig = Some(code[k]);
        let boundary = |pend: &mut Pending, line: usize, bl: &mut usize| {
            *pend = Pending::default();
            *bl = line;
        };

        // 属性 #[…] と #![…]
        if text(k) == "#" && (text(k + 1) == "[" || (text(k + 1) == "!" && text(k + 2) == "[")) {
            let inner = text(k + 1) == "!";
            let open = if inner { k + 2 } else { k + 1 };
            let mut depth = 0;
            let mut end = open;
            while end < code.len() {
                match text(end) {
                    "[" => depth += 1,
                    "]" => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                end += 1;
            }
            let body: Vec<&Token> = (open + 1..end.min(code.len())).filter_map(c).collect();
            if module_level {
                let first = body.first().map(|t| t.text.as_str()).unwrap_or("");
                let is_cfg_test = first == "cfg" && body.iter().any(|t| t.kind == Kind::Ident && t.text == "test") && !body.iter().any(|t| t.text == "not");
                // #[test] ／ #[tokio::test] ／ #[tokio::test(flavor = "…")]
                let head: Vec<&str> = body.iter().take_while(|t| t.text != "(").map(|t| t.text.as_str()).collect();
                let is_test = head.last() == Some(&"test") && head.iter().enumerate().all(|(n, s)| if n % 2 == 1 { *s == "::" } else { *s != "::" });
                if inner {
                    if is_cfg_test {
                        match frames.last_mut() {
                            Some(f) => f.test = true,
                            None => p.file_test = true,
                        }
                    }
                } else {
                    pend.cfg_test |= is_cfg_test;
                    pend.test_attr |= is_test;
                    if first == "path" && body.get(1).is_some_and(|t| t.text == "=") && body.get(2).is_some_and(|t| t.kind == Kind::String) {
                        pend.path_attr = Some(body[2].text.clone());
                    }
                }
                for bt in &body {
                    if bt.kind == Kind::String {
                        pend.texts.push(bt.text.clone());
                    }
                }
                // 属性の中のコメントも、項目の前のコメントとして集める
                let last = code.get(end).copied().unwrap_or(toks.len().saturating_sub(1));
                for ct in &toks[code[k]..=last.min(toks.len() - 1)] {
                    if ct.kind == Kind::Comment {
                        pend.texts.push(ct.text.clone());
                    }
                }
            }
            prev_orig = code.get(end).copied().or(prev_orig);
            k = end + 1;
            continue;
        }

        match code_text(t) {
            "{" => {
                let test = in_test || (module_level && pend.cfg_test);
                let module = if module_level { pend.mod_name.take() } else { None };
                frames.push(Frame { module, test });
                if module_level {
                    boundary(&mut pend, t.line, &mut boundary_line);
                }
                k += 1;
                continue;
            }
            "}" => {
                frames.pop();
                if frames.iter().all(|f| f.module.is_some()) {
                    boundary(&mut pend, t.line, &mut boundary_line);
                }
                k += 1;
                continue;
            }
            ";" if module_level => {
                boundary(&mut pend, t.line, &mut boundary_line);
                k += 1;
                continue;
            }
            _ => {}
        }

        let item_test = in_test || (module_level && pend.cfg_test);
        if module_level && t.kind == Kind::Ident {
            match t.text.as_str() {
                "mod" if c(k + 1).is_some_and(|n| n.kind == Kind::Ident) => {
                    let name = strip_raw(text(k + 1));
                    p.declared.insert((cur_m.clone(), name.clone()));
                    if text(k + 2) == ";" {
                        p.mods.push(ModDecl { m: cur_m.clone(), name, line: c(k + 1).unwrap().line, test: item_test, path_attr: pend.path_attr.take() });
                    } else {
                        pend.mod_name = Some(name);
                    }
                    k += 2;
                    continue;
                }
                "use" => {
                    let mut leaves = vec![];
                    let mut j = use_tree(&code, toks, k + 1, vec![], &mut leaves);
                    for (segs, line) in leaves {
                        p.paths.push(PathRef { m: cur_m.clone(), segs, line, via: "use", test: item_test });
                    }
                    // 文の終わり（;）の手前まで進む
                    while j < code.len() && text(j) != ";" && text(j) != "}" {
                        j += 1;
                    }
                    prev_orig = code.get(j.saturating_sub(1)).copied().or(prev_orig);
                    k = j;
                    continue;
                }
                "struct" | "enum" | "trait" | "union" | "type" if c(k + 1).is_some_and(|n| n.kind == Kind::Ident) => {
                    let n = c(k + 1).unwrap();
                    let after = text(k + 2);
                    let ok = match t.text.as_str() {
                        "union" => after == "{" || after == "<",
                        "type" => after == "=" || after == "<",
                        _ => true,
                    };
                    if ok && !item_test {
                        p.types.push((strip_raw(&n.text), n.line));
                    }
                    k += 2;
                    continue;
                }
                "fn" if c(k + 1).is_some_and(|n| n.kind == Kind::Ident) => {
                    if pend.test_attr {
                        let n = c(k + 1).unwrap();
                        let mut texts = pend.texts.clone();
                        let end = item_end(&code, toks, k + 2);
                        for bt in &toks[code[k]..=end] {
                            if bt.kind == Kind::Comment || bt.kind == Kind::String {
                                texts.push(bt.text.clone());
                            }
                        }
                        p.tests.push(TestFn { m: cur_m.clone(), name: strip_raw(&n.text), line: n.line, texts });
                        pend.test_attr = false;
                    }
                    k += 2;
                    continue;
                }
                _ => {}
            }
        }

        // 式や型の中のパス（crate::a::f() など）
        if t.kind == Kind::Ident && text(k + 1) == "::" {
            let prev = if k > 0 { text(k - 1) } else { "" };
            let vis = prev == "in" && k >= 2 && text(k - 2) == "(";
            if prev != "::" && prev != "." && !vis {
                let mut segs = vec![strip_raw(&t.text)];
                let mut line = t.line;
                let mut j = k + 1;
                while text(j) == "::" && c(j + 1).is_some_and(|n| n.kind == Kind::Ident) {
                    segs.push(strip_raw(text(j + 1)));
                    line = c(j + 1).unwrap().line;
                    j += 2;
                }
                p.paths.push(PathRef { m: cur_m.clone(), segs, line, via: "path", test: item_test });
                prev_orig = Some(code[j - 1]);
                k = j;
                continue;
            }
        }
        k += 1;
    }
    p
}

/// 項目（関数など）の終わりの語の位置（toks の中）を返す。括弧の外の ; か、本体の { … } の閉じ括弧。
fn item_end(code: &[usize], toks: &[Token], from: usize) -> usize {
    let mut depth = 0i32;
    let mut k = from;
    while k < code.len() {
        let t = &toks[code[k]];
        match code_text(t) {
            "(" | "[" => depth += 1,
            ")" | "]" => depth -= 1,
            ";" if depth <= 0 => return code[k],
            "{" if depth <= 0 => {
                let mut d = 0;
                while k < code.len() {
                    match code_text(&toks[code[k]]) {
                        "{" => d += 1,
                        "}" => {
                            d -= 1;
                            if d == 0 {
                                return code[k];
                            }
                        }
                        _ => {}
                    }
                    k += 1;
                }
                return toks.len() - 1;
            }
            _ => {}
        }
        k += 1;
    }
    toks.len().saturating_sub(1)
}

/// use の木（a::b::{c, d::e as f, *}）を、葉のパスの並びにする。次の位置を返す。
fn use_tree(code: &[usize], toks: &[Token], mut k: usize, prefix: Vec<String>, leaves: &mut Vec<(Vec<String>, usize)>) -> usize {
    let tok = |k: usize| code.get(k).map(|&i| &toks[i]);
    let text = |k: usize| tok(k).map(code_text).unwrap_or("");
    let mut segs = prefix;
    let mut line;
    if text(k) == "::" {
        if segs.is_empty() {
            segs.push("::".into());
        }
        k += 1;
    }
    loop {
        let Some(t) = tok(k) else { return k };
        if t.kind == Kind::Ident {
            segs.push(strip_raw(&t.text));
            line = t.line;
            k += 1;
            if text(k) == "::" {
                k += 1;
                continue;
            }
            break;
        }
        if t.text == "*" {
            leaves.push((segs, t.line));
            return k + 1;
        }
        if t.text == "{" {
            k += 1;
            loop {
                match text(k) {
                    "}" => return k + 1,
                    "," => k += 1,
                    "" | ";" => return k,
                    _ => {
                        let before = k;
                        k = use_tree(code, toks, k, segs.clone(), leaves);
                        if k == before {
                            k += 1;
                        }
                    }
                }
            }
        }
        return k;
    }
    if text(k) == "as" {
        k += 2;
    }
    leaves.push((segs, line));
    k
}

// ---- クレートとモジュール ----

/// ファイルが属するクレートと、モジュールの場所。
#[derive(Debug, Clone, Default)]
struct CrateCtx {
    /// Cargo.toml があるか（無ければ crate から始まるパスを解決できない）
    cargo: bool,
    /// モジュールのファイルを探す起点のフォルダー（src など）
    base: String,
    /// クレートの根のファイル（共有のモジュールなど、決まらなければ None）
    root: Option<String>,
    /// ファイルのモジュールのパス（クレートの根からの）
    file_mod: Vec<String>,
    /// 部品の名前の頭（クレートの名前）
    crate_name: String,
    /// 同じパッケージのライブラリのクレート（use <パッケージの名前>::… の行き先）。ファイルがそのクレートに属するなら None
    lib: Option<(String, String, String)>,
}

struct Crates<'a> {
    sc: &'a Scope,
    cargo_dirs: HashMap<String, Option<String>>,
}

impl Crates<'_> {
    fn exists_fs(&self, rel: &str) -> bool {
        join(&self.sc.root, rel).is_file()
    }

    /// フォルダーから上にたどって、最初に Cargo.toml があるフォルダー（"" は根）を返す。
    fn cargo_dir(&mut self, d: &str) -> Option<String> {
        if let Some(x) = self.cargo_dirs.get(d) {
            return x.clone();
        }
        let here = if d == "." || d.is_empty() { String::new() } else { d.to_string() };
        let found = if self.exists_fs(&path_join(&[&here, "Cargo.toml"])) {
            Some(here.clone())
        } else if here.is_empty() {
            None
        } else {
            let up = path_dir(&here);
            self.cargo_dir(&up)
        };
        self.cargo_dirs.insert(d.to_string(), found.clone());
        found
    }

    fn package_name(&self, cargo: &str) -> Option<String> {
        let b = std::fs::read(join(&self.sc.root, &path_join(&[cargo, "Cargo.toml"]))).ok()?;
        let s = String::from_utf8_lossy(&b);
        let mut in_pkg = false;
        for l in s.lines() {
            let l = l.trim();
            if l.starts_with('[') {
                in_pkg = l == "[package]";
                continue;
            }
            if in_pkg
                && let Some((k, v)) = l.split_once('=')
                && k.trim() == "name"
            {
                return Some(v.trim().trim_matches('"').trim_matches('\'').replace('-', "_"));
            }
        }
        None
    }

    fn ctx(&mut self, f: &str) -> CrateCtx {
        let stem = |p: &str| base(p).strip_suffix(".rs").unwrap_or(base(p)).to_string();
        let no_crate = CrateCtx { cargo: false, base: path_dir(f), root: None, file_mod: vec![], crate_name: stem(f), lib: None };
        let Some(cd) = self.cargo_dir(&path_dir(f)) else { return no_crate };
        let rel = if cd.is_empty() { f } else { &f[cd.len() + 1..] };
        let pkg = self.package_name(&cd).unwrap_or_else(|| if cd.is_empty() { "crate".into() } else { base(&cd).replace('-', "_") });
        let at = |p: &str| path_join(&[&cd, p]);
        let lib_root = at("src/lib.rs");
        let has_lib = self.exists_fs(&lib_root);
        let lib = has_lib.then(|| (pkg.clone(), at("src"), lib_root.clone()));
        let segs: Vec<&str> = rel.split('/').collect();
        let mk = |base_dir: String, root: Option<String>, name: String, lib: Option<(String, String, String)>| {
            let inner = &f[(base_dir.len() + 1).min(f.len())..];
            let mut m: Vec<String> = inner.strip_suffix(".rs").unwrap_or(inner).split('/').map(String::from).collect();
            if m.last().is_some_and(|x| x == "mod") {
                m.pop();
            }
            let file_mod = if root.as_deref() == Some(f) { vec![] } else { m };
            CrateCtx { cargo: true, base: base_dir, root, file_mod, crate_name: name, lib }
        };
        match segs.as_slice() {
            ["src", "lib.rs"] => mk(at("src"), Some(f.into()), pkg, None),
            ["src", "main.rs"] => mk(at("src"), Some(f.into()), pkg, lib),
            ["src", "bin", x] => mk(at("src/bin"), Some(f.into()), stem(x), lib),
            ["src", "bin", d, ..] => mk(at(&format!("src/bin/{d}")), Some(at(&format!("src/bin/{d}/main.rs"))), d.replace('-', "_"), lib),
            ["src", ..] => {
                if has_lib {
                    mk(at("src"), Some(lib_root), pkg, None)
                } else {
                    mk(at("src"), Some(at("src/main.rs")), pkg, None)
                }
            }
            [t @ ("tests" | "benches" | "examples"), x] if x.ends_with(".rs") => mk(at(t), Some(f.into()), stem(x), lib),
            [t @ ("tests" | "benches" | "examples"), d, ..] => {
                let main = at(&format!("{t}/{d}/main.rs"));
                if self.exists_fs(&main) {
                    mk(at(&format!("{t}/{d}")), Some(main), d.replace('-', "_"), lib)
                } else {
                    // 複数のテストのクレートで共有するモジュール（tests/common/mod.rs など）
                    mk(at(t), None, (*t).into(), lib)
                }
            }
            ["build.rs"] => mk(cd.clone(), Some(f.into()), "build_script_build".into(), None),
            _ => no_crate,
        }
    }
}

/// クレートの根からのモジュールのパスを、ファイルにする（いちばん長く当てはまるもの。無ければ根のファイル）。
fn module_file(exists: &HashSet<&str>, base_dir: &str, root: Option<&str>, abs: &[String]) -> Option<String> {
    for n in (1..=abs.len()).rev() {
        let p = path_join(&[base_dir, &abs[..n].join("/")]);
        for c in [format!("{p}.rs"), format!("{p}/mod.rs")] {
            if exists.contains(c.as_str()) {
                return Some(c);
            }
        }
    }
    root.filter(|r| exists.contains(r)).map(String::from)
}

enum Resolved {
    File(String),
    /// 外のクレート（依存にしない）
    External,
    /// crate から始まるが、クレートの根が決まらない
    NoCrate,
}

/// パスをファイルにする。
fn resolve(exists: &HashSet<&str>, cx: &CrateCtx, declared: &HashSet<(Vec<String>, String)>, inner: &[String], segs: &[String]) -> Resolved {
    let mut cur = cx.file_mod.clone();
    cur.extend(inner.iter().cloned());
    let first = segs.first().map(|s| s.as_str()).unwrap_or("");
    let (base_dir, root, mut abs): (&str, Option<&str>, Vec<String>) = match first {
        "crate" => {
            if !cx.cargo {
                return Resolved::NoCrate;
            }
            (&cx.base, cx.root.as_deref(), segs[1..].to_vec())
        }
        "self" => (&cx.base, cx.root.as_deref(), [cur.as_slice(), &segs[1..]].concat()),
        "super" => {
            let n = segs.iter().take_while(|s| *s == "super").count();
            if n > cur.len() {
                return Resolved::External;
            }
            (&cx.base, cx.root.as_deref(), [&cur[..cur.len() - n], &segs[n..]].concat())
        }
        x if declared.contains(&(inner.to_vec(), x.to_string())) => (&cx.base, cx.root.as_deref(), [cur.as_slice(), segs].concat()),
        x if cx.lib.as_ref().is_some_and(|l| l.0 == x) => {
            let l = cx.lib.as_ref().unwrap();
            (&l.1, Some(l.2.as_str()), segs[1..].to_vec())
        }
        _ => return Resolved::External,
    };
    if abs.last().is_some_and(|s| s == "self") {
        abs.pop();
    }
    match module_file(exists, base_dir, root, &abs) {
        Some(f) => Resolved::File(f),
        None => Resolved::External,
    }
}

fn is_test_path(f: &str) -> bool {
    format!("/{f}").contains("/tests/") || base(f) == "tests.rs"
}

/// 検査範囲の Rust のファイルを読む。
pub fn observe(sc: &Scope, rd: &spec::Reader, tool_version: &str) -> (Vec<Fact>, Vec<Unread>) {
    let mut e = Emitter::new(sc, "rust", tool_version);
    let exists: HashSet<&str> = sc.files.iter().map(|s| s.as_str()).collect();
    let mut crates = Crates { sc, cargo_dirs: HashMap::new() };
    struct File {
        f: String,
        digest: String,
        parsed: Parsed,
        cx: CrateCtx,
        src: String,
    }
    let mut files: Vec<File> = vec![];
    // #[cfg(test)] mod x; で読み込むファイルは、テストのコード
    let mut test_files: HashSet<String> = HashSet::new();
    for f in e.files(&[".rs"]) {
        let Some((src, digest)) = e.read(&f, &rd.encoding) else { continue };
        let parsed = parse(&lex(&src));
        let cx = crates.ctx(&f);
        for md in &parsed.mods {
            if (md.test || parsed.file_test)
                && let Some(t) = mod_target(&exists, &cx, &f, md)
            {
                test_files.insert(t);
            }
        }
        files.push(File { f, digest, parsed, cx, src });
    }
    for File { f, digest, parsed, cx, src } in &files {
        let test = parsed.file_test || is_test_path(f) || test_files.contains(f);
        match sc.place_of(f) {
            None => {
                if !test {
                    e.mapped(f);
                }
            }
            Some(place) => {
                let mut name = cx.crate_name.clone();
                for s in &cx.file_mod {
                    name = format!("{name}::{s}");
                }
                let ev = e.ev(f, 1, digest);
                if !e.unit(f, &place, &name, ev) {
                    continue;
                }
                if !test {
                    for (t, line) in &parsed.types {
                        let ev = e.ev(f, *line, digest);
                        e.type_decl(f, t, &place, ev);
                        e.type_fields(f, t, src, *line, f, digest);
                    }
                    relations(&mut e, &exists, f, digest, parsed, cx);
                }
            }
        }
        for t in &parsed.tests {
            let mut path = cx.file_mod.clone();
            path.extend(t.m.iter().cloned());
            path.push(t.name.clone());
            let full = path.join("::");
            let texts: Vec<&str> = t.texts.iter().map(|s| s.as_str()).collect();
            for id in ac_ids(&t.name, &texts) {
                let ev = e.ev(f, t.line, digest);
                e.test(&id, &full, f, ev);
            }
        }
    }
    e.finish()
}

/// mod x; の行き先のファイル。
fn mod_target(exists: &HashSet<&str>, cx: &CrateCtx, f: &str, md: &ModDecl) -> Option<String> {
    if let Some(p) = &md.path_attr {
        let t = path_join(&[&path_dir(f), p]);
        return exists.contains(t.as_str()).then_some(t);
    }
    let mut abs = cx.file_mod.clone();
    abs.extend(md.m.iter().cloned());
    abs.push(md.name.clone());
    let p = path_join(&[&cx.base, &abs.join("/")]);
    [format!("{p}.rs"), format!("{p}/mod.rs")].into_iter().find(|c| exists.contains(c.as_str()))
}

fn relations(e: &mut Emitter, exists: &HashSet<&str>, f: &str, digest: &str, p: &Parsed, cx: &CrateCtx) {
    let via = |v: &str| vec![("via".to_string(), Value::str(v))];
    for md in &p.mods {
        if md.test {
            continue;
        }
        // mod x; は組み込みの宣言なので依存にしない。読み込む先が無いときだけ未観測にする
        if mod_target(exists, cx, f, md).is_none() {
            e.unread_add(&format!("{f}:{} の mod {}", md.line, md.name), "読み込む先のファイルが検査範囲に無い");
        }
    }
    let mut no_crate = false;
    for r in &p.paths {
        if r.test {
            continue;
        }
        match resolve(exists, cx, &p.declared, &r.m, &r.segs) {
            Resolved::File(t) => {
                let ev = e.ev(f, r.line, digest);
                e.rel(f, &t, ev, via(r.via));
            }
            Resolved::External => {}
            Resolved::NoCrate => no_crate = true,
        }
    }
    if no_crate {
        e.unread_add(&format!("{f} の crate:: のパス"), "Cargo.toml が無く、クレートの根を特定できない");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telescope::testutil as tt;

    fn idents(ts: &[Token]) -> Vec<String> {
        ts.iter().filter(|t| t.kind == Kind::Ident).map(|t| t.text.clone()).collect()
    }

    // 文字列・コメントの中の語を、コードの語として読まない。生の文字列・入れ子のコメント・文字とライフタイムを分ける。
    #[test]
    fn lex_rust() {
        let src = concat!(
            "let a = r#\"use crate::x; \"quoted\" \"#;\n",
            "/* outer /* inner use crate::y; */ still comment */ let b = 1;\n",
            "fn f<'a>(x: &'a str) -> char { let c = '\\''; let d = 'x'; let e = b'\"'; 'outer: loop {} }\n",
            "let s = \"multi\nline use crate::z;\"; let t = br##\"a\"#b\"##;\n",
            "struct 注文;\n",
        );
        let ts = lex(src);
        let ids = idents(&ts).join(" ");
        assert_eq!(ids, "let a let b fn f x str char let c let d let e loop let s let t struct 注文");
        let strs: Vec<&str> = ts.iter().filter(|t| t.kind == Kind::String).map(|t| t.text.as_str()).collect();
        assert_eq!(strs, vec!["use crate::x; \"quoted\" ", "'", "x", "\"", "multi\nline use crate::z;", "a\"#b"]);
        let comments: Vec<&str> = ts.iter().filter(|t| t.kind == Kind::Comment).map(|t| t.text.as_str()).collect();
        assert_eq!(comments, vec![" outer /* inner use crate::y; */ still comment "]);
        let lifetimes: Vec<&str> = ts.iter().filter(|t| t.text.starts_with('\'') && t.kind == Kind::Punct).map(|t| t.text.as_str()).collect();
        assert_eq!(lifetimes, vec!["'a", "'a", "'outer"]);
        assert_eq!(ts.iter().find(|t| t.text == "注文").unwrap().line, 6, "行の数え方が違います");
    }

    #[test]
    fn use_trees() {
        let toks = lex("use crate::a::{self, b::C, d::{e as f, *}};\nuse ::ext::x;\nuse std::io;\n");
        let p = parse(&toks);
        let got: Vec<String> = p.paths.iter().map(|r| format!("{}@{}", r.segs.join("::"), r.line)).collect();
        assert_eq!(got, vec!["crate::a::self@1", "crate::a::b::C@1", "crate::a::d::e@1", "crate::a::d@1", "::::ext::x@2", "std::io@3"]);
    }

    // 項目：モジュール（入れ子・#[cfg(test)]）・型・テスト関数と、ID を集める範囲。
    #[test]
    fn parse_items() {
        let src = r#"//! クレートの説明 AC-0009-01
mod a;
#[path = "other.rs"]
mod b;
pub struct Order { id: u32 } // AC-0009-02 は行末コメント
pub(crate) enum Kind { A }
pub trait Repo { type Item; fn get(&self); }
type Id = u32;
union U { a: u32 }
macro_rules! m { () => { struct NotAType; } }
fn f() { struct Local; crate::a::g(); }
impl Order { pub fn new() -> Self { Self { id: 0 } } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::Db;
    struct TestOnly;

    /// AC-0001-01
    #[test]
    fn places() {}

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_0001_02_rounds() {
        assert_eq!(1, 1, "AC-0001-03");
    }

    fn helper() {} // AC-0009-03
    mod inner {
        #[test]
        fn deep() {}
    }
}
"#;
        let p = parse(&lex(src));
        let mods: Vec<String> = p.mods.iter().map(|m| format!("{}:{}:{:?}", m.name, m.test, m.path_attr)).collect();
        assert_eq!(mods, vec!["a:false:None", "b:false:Some(\"other.rs\")"]);
        let types: Vec<&str> = p.types.iter().map(|t| t.0.as_str()).collect();
        assert_eq!(types, vec!["Order", "Kind", "Repo", "Id", "U"]);
        let tests: Vec<String> = p.tests.iter().map(|t| format!("{}::{}@{}", t.m.join("::"), t.name, t.line)).collect();
        assert_eq!(tests, vec!["tests::places@22", "tests::ac_0001_02_rounds@25", "tests::inner::deep@32"]);
        assert!(p.tests[0].texts.iter().any(|s| s.contains("AC-0001-01")));
        assert!(!p.tests[0].texts.iter().any(|s| s.contains("AC-0009")), "{:?}", p.tests[0].texts);
        assert!(p.tests[1].texts.iter().any(|s| s.contains("AC-0001-03")));
        assert!(!p.tests[2].texts.iter().any(|s| s.contains("AC-0009")), "{:?}", p.tests[2].texts);
        let paths: Vec<String> = p.paths.iter().map(|r| format!("{}:{}:{}", r.segs.join("::"), r.via, r.test)).collect();
        assert!(paths.contains(&"crate::a::g:path:false".to_string()), "{paths:?}");
        assert!(paths.contains(&"crate::infra::Db:use:true".to_string()), "{paths:?}");
        assert!(p.declared.contains(&(vec![], "tests".to_string())));
        assert!(p.declared.contains(&(vec!["tests".to_string()], "inner".to_string())));
    }

    // 文字列や文字の中の { ; # は、括弧や区切りとして数えない（モジュールの直下かどうかを取り違えない）。
    #[test]
    fn strings_do_not_open_blocks() {
        let src = "fn f() -> &'static str { let _ = '{'; \"{\" }\nconst S: &str = \"#[test]\";\n#[cfg(test)]\nmod tests {\n    use crate::x::Y;\n    #[test]\n    fn t() {}\n}\nstruct After;\n";
        let p = parse(&lex(src));
        assert_eq!(p.paths.iter().map(|r| (r.via, r.test)).collect::<Vec<_>>(), vec![("use", true)]);
        assert_eq!(p.tests.iter().map(|t| format!("{}::{}", t.m.join("::"), t.name)).collect::<Vec<_>>(), vec!["tests::t"]);
        assert_eq!(p.types, vec![("After".to_string(), 9)]);
    }

    fn reader() -> spec::Reader {
        spec::Reader { lang: "rust".into(), by: "telescope".into(), ..Default::default() }
    }

    // Rust の読み取り：ファイルを部品にし、型の宣言・mod と use とパスの依存（crate・super・self・宣言したモジュール・
    // パッケージの名前）・テストと受入基準の結び付き（cargo test の名前）・見つからない mod の未観測を出す。
    #[test]
    fn observe_rust() {
        let root = tt::write(&[
            ("Cargo.toml", "[package]\nname = \"shop-app\"\nversion = \"0.1.0\"\n\n[dependencies]\nname = \"x\"\n"),
            ("src/lib.rs", "pub mod ordering;\npub mod infra;\nmod missing;\n"),
            ("src/main.rs", "use shop_app::ordering::domain::Order;\nfn main() { let _ = Order::new(); }\n"),
            ("src/ordering/mod.rs", "pub mod domain;\n"),
            (
                "src/ordering/domain.rs",
                r#"use std::collections::HashMap;
use serde::Serialize;
use crate::infra::db::{self, Db};
use super::super::infra;

pub struct Order { db: Db }
pub enum Status { Open }
pub type Id = u64;

impl Order {
    pub fn new() -> Self { crate::infra::make(); todo!() }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod inline {
    use crate::infra::fake::Fake;
    // AC-0001-01
    #[test]
    fn places() { let _ = Fake; }
}
"#,
            ),
            ("src/ordering/domain/tests.rs", "use crate::infra::db::Db;\n#[test]\nfn ac_0001_02_rounds() {}\n"),
            ("src/infra/mod.rs", "pub mod db;\npub mod fake;\npub fn make() {}\n"),
            ("src/infra/db.rs", "pub struct Db;\n"),
            ("src/infra/fake.rs", "pub struct Fake;\n"),
            ("tests/api.rs", "mod common;\nuse shop_app::ordering::domain::Order;\n/// AC-0001-03\n#[test]\nfn api_works() {}\n"),
            ("tests/common/mod.rs", "pub fn setup() {}\n"),
        ]);
        let sc = tt::scope(
            root.path(),
            &["src/**", "tests/**"],
            &["src/ordering/**=ordering/domain", "src/infra/**=ordering/infrastructure", "src/*.rs=ordering/application", "tests/**=ordering/test"],
        );
        let (facts, unread) = observe(&sc, &reader(), "0.1.0");
        let lines = tt::lines(&facts);
        tt::has(&lines, &["is_unit", "src/ordering/domain.rs", "name=shop_app::ordering::domain", "layer=domain", "lang=rust"]);
        tt::has(&lines, &["is_unit", "src/lib.rs", "name=shop_app"]);
        tt::has(&lines, &["declares_type", "src/ordering/domain.rs.Order"]);
        tt::has(&lines, &["declares_type", "src/ordering/domain.rs.Status"]);
        tt::has(&lines, &["declares_type", "src/ordering/domain.rs.Id"]);
        tt::has(&lines, &["depends_on", "src/ordering/domain.rs", "target=src/infra/db.rs", "via=use", "to_layer=infrastructure"]);
        tt::has(&lines, &["depends_on", "src/ordering/domain.rs", "target=src/infra/mod.rs", "via=use"]); // super::super::infra
        tt::none(&lines, &["depends_on", "src/ordering/domain.rs", "target=src/infra/fake.rs"]); // #[cfg(test)] の中の use は依存にしない
        tt::none(&lines, &["depends_on", "src/ordering/domain/tests.rs"]); // #[cfg(test)] mod tests; のファイルはテストのコード
        tt::none(&lines, &["depends_on", "src/ordering/domain.rs", "target=src/ordering/domain/tests.rs"]);
        tt::none(&lines, &["depends_on", "src/lib.rs", "target=src/ordering/mod.rs"]); // mod x; は依存にしない
        tt::none(&lines, &["depends_on", "src/ordering/mod.rs", "target=src/ordering/domain.rs"]);
        tt::has(&lines, &["depends_on", "src/main.rs", "target=src/ordering/domain.rs", "via=use"]); // パッケージの名前から
        tt::none(&lines, &["depends_on", "tests/api.rs"]); // tests/ はテストのコード
        tt::has(&lines, &["tested_by", "AC-0001-01", "test=ordering::domain::inline::places", "file=src/ordering/domain.rs", "lang=rust"]);
        tt::has(&lines, &["tested_by", "AC-0001-02", "test=ordering::domain::tests::ac_0001_02_rounds"]);
        tt::has(&lines, &["tested_by", "AC-0001-03", "test=api_works", "file=tests/api.rs"]);
        let un = tt::unread(&unread).join("\n");
        assert!(un.contains("src/lib.rs:3 の mod missing：読み込む先のファイルが検査範囲に無い"), "{un}");
        assert_eq!(unread.len(), 1, "{un}");
        // 式の中のパス（crate::infra::make()）は、use と同じ行き先なので、先に読んだ use の依存にまとまる
        let dom: Vec<&String> = lines.iter().filter(|l| l.starts_with("depends_on src/ordering/domain.rs ")).collect();
        assert_eq!(dom.len(), 2, "{dom:?}");
    }

    // Cargo.toml が無ければ、crate から始まるパスは解決できない（未観測）。mod と super は、ファイルの場所から解決する。
    // コンテキストに対応していないファイルも、テストは読む。
    #[test]
    fn observe_without_cargo() {
        let root = tt::write(&[
            ("src/a.rs", "mod b;\nuse crate::c::D;\n"),
            ("src/b.rs", "pub struct B;\n"),
            ("tools/x.rs", "#[test]\nfn ac_0002_01_tool() {}\n"),
        ]);
        let sc = tt::scope(root.path(), &["src/**", "tools/**"], &["src/**=a/domain"]);
        let (facts, unread) = observe(&sc, &reader(), "0.1.0");
        let lines = tt::lines(&facts);
        tt::has(&lines, &["is_unit", "src/a.rs", "name=a"]);
        tt::none(&lines, &["depends_on", "src/a.rs", "target=src/b.rs"]); // mod b; は依存にしない
        tt::has(&lines, &["tested_by", "AC-0002-01", "test=ac_0002_01_tool", "file=tools/x.rs"]);
        let un = tt::unread(&unread);
        assert_eq!(
            un,
            vec![
                "src/a.rs の crate:: のパス：Cargo.toml が無く、クレートの根を特定できない",
                "tools の rust のコード（1 ファイル）：コンテキストの対応が無い（field.yaml の code.contexts）"
            ]
        );
    }
}

//! Python のコード解析。字句解析で、法則に要る観測事実だけを読む。
//! 部品はファイル（モジュール）。import と from … import（相対の import を含む）を依存として読む。

use std::collections::HashSet;

use super::clex::{byte_str, decode_rune, is_digit, is_letter};
use super::typescript::{path_dir, path_join};
use super::{Emitter, Scope, Unread, ac_ids};
use crate::fact::Fact;
use crate::spec;
use crate::util::base;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum K {
    Ident,
    Str,
    Punct,
    Comment,
    /// 論理行の終わり（括弧の中の改行と、\ による継続は含まない）
    Newline,
    Number,
}

#[derive(Debug, Clone)]
struct Tok {
    kind: K,
    text: String,
    line: usize,
}

/// Python の字句解析を行う。文字列（接頭辞 r・b・f・u、三重引用符）とコメントを正しく飛ばす。
fn lex(src: &str) -> Vec<Tok> {
    let s = src.as_bytes();
    let mut out: Vec<Tok> = vec![];
    let (mut line, mut depth) = (1usize, 0usize);
    let mut i = 0;
    let txt = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    while i < s.len() {
        let c = s[i];
        if c == b'\n' {
            if depth == 0 && out.last().is_some_and(|t| t.kind != K::Newline) {
                out.push(Tok { kind: K::Newline, text: String::new(), line });
            }
            line += 1;
            i += 1;
            continue;
        } else if c == b'\\' && i + 1 < s.len() && s[i + 1] == b'\n' {
            line += 1;
            i += 2;
            continue;
        } else if matches!(c, b' ' | b'\t' | b'\r' | 0x0c) {
        } else if c == b'#' {
            let start = i + 1;
            while i < s.len() && s[i] != b'\n' {
                i += 1;
            }
            out.push(Tok { kind: K::Comment, text: txt(&s[start..i]), line });
            continue;
        } else if is_str_start(&s[i..]) {
            let l0 = line;
            while s[i] != b'"' && s[i] != b'\'' {
                i += 1; // 接頭辞
            }
            let q = s[i];
            let triple = i + 2 < s.len() && s[i + 1] == q && s[i + 2] == q;
            let mut b: Vec<u8> = vec![];
            if triple {
                i += 3;
                let end = s[i..].windows(3).position(|w| w == [q, q, q]).unwrap_or(s.len() - i);
                b.extend_from_slice(&s[i..i + end]);
                line += s[i..i + end].iter().filter(|&&x| x == b'\n').count();
                i += end + 3;
            } else {
                i += 1;
                while i < s.len() && s[i] != q && s[i] != b'\n' {
                    if s[i] == b'\\' && i + 1 < s.len() {
                        b.push(s[i + 1]);
                        i += 2;
                        continue;
                    }
                    b.push(s[i]);
                    i += 1;
                }
                if i < s.len() && s[i] == q {
                    i += 1;
                }
            }
            out.push(Tok { kind: K::Str, text: txt(&b), line: l0 });
            continue;
        } else if is_ident_start(&s[i..]) {
            let start = i;
            while i < s.len() && is_ident_part(&s[i..]) {
                i += decode_rune(&s[i..]).1;
            }
            out.push(Tok { kind: K::Ident, text: txt(&s[start..i]), line });
            continue;
        } else if c.is_ascii_digit() {
            let start = i;
            while i < s.len() && (is_ident_part(&s[i..]) || s[i] == b'.') {
                i += 1;
            }
            out.push(Tok { kind: K::Number, text: txt(&s[start..i]), line });
            continue;
        } else {
            if c == b'(' || c == b'[' || c == b'{' {
                depth += 1;
            } else if (c == b')' || c == b']' || c == b'}') && depth > 0 {
                depth -= 1;
            }
            out.push(Tok { kind: K::Punct, text: byte_str(c), line });
        }
        i += 1;
    }
    out
}

fn is_str_start(s: &[u8]) -> bool {
    let mut j = 0;
    while j < s.len() && j < 3 && b"rRbBuUfF".contains(&s[j]) {
        j += 1;
    }
    j < s.len() && (s[j] == b'"' || s[j] == b'\'')
}

fn is_ident_start(s: &[u8]) -> bool {
    let (r, _) = decode_rune(s);
    r == '_' || is_letter(r)
}

fn is_ident_part(s: &[u8]) -> bool {
    let (r, _) = decode_rune(s);
    r == '_' || is_letter(r) || is_digit(r)
}

/// 検査範囲の Python のファイルを読む。
pub fn observe(sc: &Scope, rd: &spec::Reader, tool_version: &str) -> (Vec<Fact>, Vec<Unread>) {
    let mut e = Emitter::new(sc, "python", tool_version);
    let exists: HashSet<&str> = sc.files.iter().map(|s| s.as_str()).collect();
    // モジュールの探索の起点：根と、include のパターンの最初のフォルダー
    let mut roots: Vec<String> = vec![String::new()];
    for f in &sc.files {
        if let Some(i) = f.find('/')
            && i > 0
        {
            let r = &f[..i];
            if !roots.iter().any(|x| x == r) {
                roots.push(r.to_string());
            }
        }
    }
    for f in e.files(&[".py"]) {
        let Some((src, digest)) = e.read(&f, &rd.encoding) else { continue };
        let toks = lex(&src);
        let test = is_test_file(&f);
        let Some(place) = sc.place_of(&f) else {
            if test {
                tests(&mut e, &f, &digest, &toks);
            } else {
                e.mapped(&f);
            }
            continue;
        };
        let b = base(&f);
        let ev = e.ev(&f, 1, &digest);
        if !e.unit(&f, &place, b.strip_suffix(".py").unwrap_or(b), ev) {
            continue;
        }
        if test {
            tests(&mut e, &f, &digest, &toks);
            continue;
        }
        let code: Vec<Tok> = toks.iter().filter(|t| t.kind != K::Comment).cloned().collect();
        let mut i = 0;
        while i < code.len() {
            let t = &code[i];
            if t.kind != K::Ident {
                i += 1;
                continue;
            }
            let start_of_line = i == 0 || code[i - 1].kind == K::Newline || (code[i - 1].kind == K::Punct && code[i - 1].text == ":");
            if t.text == "class" && start_of_line && i + 1 < code.len() && code[i + 1].kind == K::Ident {
                let ev = e.ev(&f, code[i + 1].line, &digest);
                e.type_decl(&f, &code[i + 1].text, &place, ev);
                e.type_fields(&f, &code[i + 1].text, &src, code[i + 1].line, &f, &digest);
            } else if t.text == "import" && start_of_line {
                let mut j = i + 1;
                while j < code.len() && code[j].kind != K::Newline {
                    let (name, mut k) = dotted(&code, j);
                    if !name.is_empty() {
                        add_rel(&mut e, &f, &digest, &resolve(&exists, &roots, &f, &name), t.line);
                    }
                    while k < code.len() && code[k].kind != K::Newline && code[k].text != "," {
                        k += 1; // as 別名
                    }
                    if k < code.len() && code[k].text == "," {
                        k += 1;
                    }
                    j = k;
                }
            } else if t.text == "from" && start_of_line {
                // from .a.b import c, d
                let mut j = i + 1;
                let mut dots = 0;
                while j < code.len() && code[j].text == "." {
                    dots += 1;
                    j += 1;
                }
                // from . import x のように、. の直後が import なら、モジュールの名前は無い（import を名前として読まない）
                let (mut module, mut k) = (String::new(), j);
                if j < code.len() && code[j].text != "import" {
                    (module, k) = dotted(&code, j);
                }
                if k >= code.len() || code[k].text != "import" {
                    i += 1;
                    continue;
                }
                let prefix = ".".repeat(dots);
                let mut names: Vec<&str> = vec![];
                k += 1;
                while k < code.len() && code[k].kind != K::Newline {
                    if code[k].kind == K::Ident && code[k].text != "as" && matches!(code[k - 1].text.as_str(), "import" | "," | "(") {
                        names.push(&code[k].text);
                    }
                    k += 1;
                }
                let mut resolved = false;
                for n in names {
                    // from pkg import name の name は、サブモジュールのこともある
                    let target = resolve(&exists, &roots, &f, &format!("{prefix}{}", join(&module, n)));
                    if !target.is_empty() {
                        add_rel(&mut e, &f, &digest, &target, t.line);
                        resolved = true;
                    }
                }
                if !resolved {
                    add_rel(&mut e, &f, &digest, &resolve(&exists, &roots, &f, &format!("{prefix}{module}")), t.line);
                }
            } else if (t.text == "import_module" || t.text == "__import__") && i + 2 < code.len() && code[i + 1].text == "(" {
                if code[i + 2].kind == K::Str && i + 3 < code.len() && code[i + 3].text == ")" {
                    add_rel(&mut e, &f, &digest, &resolve(&exists, &roots, &f, &code[i + 2].text), t.line);
                } else {
                    e.unread_add(&format!("{f}:{} の {}", t.line, t.text), "読み込む先が変数で、ソースから決まらない");
                }
            }
            i += 1;
        }
    }
    e.finish()
}

fn add_rel(e: &mut Emitter, f: &str, digest: &str, target: &str, line: usize) {
    if !target.is_empty() {
        let ev = e.ev(f, line, digest);
        e.rel(f, target, ev, vec![]);
    }
}

fn join(a: &str, b: &str) -> String {
    if a.is_empty() { b.to_string() } else { format!("{a}.{b}") }
}

/// a.b.c の形の名前を読む。
fn dotted(code: &[Tok], mut i: usize) -> (String, usize) {
    let mut parts: Vec<&str> = vec![];
    while i < code.len() && code[i].kind == K::Ident {
        parts.push(&code[i].text);
        if i + 2 < code.len() && code[i + 1].text == "." && code[i + 2].kind == K::Ident {
            i += 2;
            continue;
        }
        i += 1;
        break;
    }
    (parts.join("."), i)
}

/// モジュールの名前（先頭の . は相対）をリポジトリの中のファイルにする。見つからなければ ""（外のパッケージ）。
fn resolve(exists: &HashSet<&str>, roots: &[String], from: &str, name: &str) -> String {
    let dots = name.bytes().take_while(|&c| c == b'.').count();
    let rest = name[dots..].replace('.', "/");
    let bases: Vec<String> = if dots > 0 {
        let mut b = path_dir(from);
        for _ in 1..dots {
            b = path_dir(&b);
        }
        vec![b]
    } else {
        roots.to_vec()
    };
    for b in &bases {
        let p = if rest.is_empty() { b.clone() } else { path_join(&[b, &rest]) };
        for c in [format!("{p}.py"), format!("{p}/__init__.py")] {
            if exists.contains(c.as_str()) {
                return c;
            }
        }
    }
    String::new()
}

fn is_test_file(f: &str) -> bool {
    let b = base(f);
    b.starts_with("test_") || b.ends_with("_test.py") || b == "tests.py"
}

/// from より後で、括弧の外にある語 want の位置（無ければ終わり）。
fn outside_brackets(toks: &[Tok], from: usize, want: &dyn Fn(&Tok) -> bool) -> usize {
    let mut depth = 0i32;
    for (j, t) in toks.iter().enumerate().skip(from) {
        if depth == 0 && want(t) {
            return j;
        }
        if t.kind == K::Punct {
            match t.text.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                _ => {}
            }
        }
    }
    toks.len()
}

/// test で始まる関数と、受入基準の ID を読む。ID は、関数の名前、直前のコメント、docstring から集める。
/// 直前のコメントと関数の間には、デコレーター（引数があってもよい）と async があってよい。
fn tests(e: &mut Emitter, f: &str, digest: &str, toks: &[Tok]) {
    let mut comments: Vec<String> = vec![];
    let mut last_line = 0; // 直前の（コメントでも改行でもない）語の行
    let mut i = 0;
    while i < toks.len() {
        let t = &toks[i];
        match t.kind {
            // 行末のコメントは、その行のもの（次のテストのものではない）
            K::Comment if t.line != last_line => comments.push(t.text.clone()),
            K::Comment | K::Newline => {}
            K::Punct if t.text == "@" && (i == 0 || t.line != last_line) => {
                // デコレーター：行の終わりまで飛ばす。中のコメントは、この関数のもの
                let end = outside_brackets(toks, i, &|t| t.kind == K::Newline);
                comments.extend(toks[i..end].iter().filter(|t| t.kind == K::Comment).map(|t| t.text.clone()));
                i = end;
                continue;
            }
            K::Ident if t.text == "async" => {}
            K::Ident if t.text == "def" && toks.get(i + 1).is_some_and(|n| n.kind == K::Ident && n.text.starts_with("test")) => {
                let name = &toks[i + 1].text;
                let mut texts = std::mem::take(&mut comments);
                // 関数の頭の : （引数の型の : は括弧の中）の後の最初の文字列が docstring
                let colon = outside_brackets(toks, i + 2, &|t| t.kind == K::Punct && t.text == ":");
                if let Some(d) = toks.iter().skip(colon + 1).find(|t| t.kind != K::Newline && t.kind != K::Comment).filter(|t| t.kind == K::Str) {
                    texts.push(d.text.clone());
                }
                let refs: Vec<&str> = texts.iter().map(|s| s.as_str()).collect();
                for id in ac_ids(name, &refs) {
                    let ev = e.ev(f, toks[i + 1].line, digest);
                    e.test(&id, name, f, ev);
                }
            }
            _ => comments.clear(),
        }
        if t.kind != K::Comment && t.kind != K::Newline {
            last_line = t.line;
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telescope::testutil as tt;

    fn probe(files: &[(&str, &str)], places: &[&str]) -> (Vec<String>, String) {
        let root = tt::write(files);
        let sc = tt::scope(root.path(), &["src/**"], places);
        let rd = spec::Reader { lang: "python".into(), by: "telescope".into(), ..Default::default() };
        let (facts, unread) = observe(&sc, &rd, "0.1.0");
        (tt::lines(&facts), tt::unread(&unread).join("\n"))
    }

    // テストの書き方と、ID の付く範囲
    #[test]
    fn test_forms() {
        let src = r#"def test_a():
    x = 1  # AC-0001-09 は別の試験で確認する

def test_b(tmp: Path, n: int = 1) -> dict[str, int]:
    """AC-0001-01の確認"""

# AC-0001-02
@pytest.mark.parametrize("a,b", [(1, 2),
    (3, 4)])
@pytest.mark.slow
async def test_c(a, b):
    pass

def test_ac_0001_03_and_ac_0001_04():
    pass
"#;
        let (lines, _) = probe(&[("src/test_x.py", src)], &[]);
        let mut got: Vec<&String> = lines.iter().filter(|l| l.contains("tested_by")).collect();
        got.sort();
        assert_eq!(got.len(), 4, "{got:?}");
        tt::has(&lines, &["tested_by", "AC-0001-01", "test=test_b"]);
        tt::has(&lines, &["tested_by", "AC-0001-02", "test=test_c"]);
        tt::has(&lines, &["tested_by", "AC-0001-03"]);
        tt::has(&lines, &["tested_by", "AC-0001-04"]);
    }

    // Python の読み取り：ファイルを部品にし、クラスの宣言・import の依存（絶対・相対・from . import）・テストと受入基準の結び付き・
    // 変数で読み込む先を決める import の未観測を出す。
    #[test]
    fn observe_python() {
        let (lines, un) = probe(
            &[
                ("src/settlement/__init__.py", ""),
                ("src/settlement/domain/__init__.py", ""),
                (
                    "src/settlement/domain/settlement.py",
                    r#""""精算"""
import os
from decimal import Decimal
from settlement.infrastructure.ledger import Ledger
from ..infrastructure import ledger as l2
from . import money


class Settlement:
    def total(self):
        s = "class NotAType: pass"
        return 0


def helper():
    pass
"#,
                ),
                ("src/settlement/domain/money.py", "class Money:\n    pass\n"),
                ("src/settlement/infrastructure/__init__.py", ""),
                (
                    "src/settlement/infrastructure/ledger.py",
                    r#"import importlib

class Ledger:
    pass

def load(name):
    return importlib.import_module(name)
"#,
                ),
                (
                    "src/settlement/domain/test_settlement.py",
                    r#"# AC-0001-01
def test_floor():
    pass


def test_ac_0001_02_rounding():
    """端数"""


def test_doc():
    """AC-0001-03 の確かめ"""


class TestGroup:
    # AC-0001-04
    def test_in_class(self):
        pass


def helper_ac_0009_09():
    pass
"#,
                ),
            ],
            &["src/settlement/domain/**=settlement/domain", "src/settlement/infrastructure/**=settlement/infrastructure"],
        );
        tt::has(&lines, &["is_unit", "src/settlement/domain/settlement.py", "layer=domain"]);
        tt::has(&lines, &["declares_type", "src/settlement/domain/settlement.py.Settlement"]);
        tt::none(&lines, &["declares_type", "name=NotAType"]); // 文字列の中の class は読まない
        tt::has(&lines, &["depends_on", "src/settlement/domain/settlement.py", "target=src/settlement/infrastructure/ledger.py", "to_layer=infrastructure"]);
        tt::has(&lines, &["depends_on", "src/settlement/domain/settlement.py", "target=src/settlement/domain/money.py"]); // from . import money
        tt::none(&lines, &["depends_on", "target=os"]); // 標準ライブラリは依存にしない
        tt::has(&lines, &["tested_by", "AC-0001-01", "test=test_floor"]);
        tt::has(&lines, &["tested_by", "AC-0001-02", "test=test_ac_0001_02_rounding"]);
        tt::has(&lines, &["tested_by", "AC-0001-03", "test=test_doc"]);
        tt::has(&lines, &["tested_by", "AC-0001-04", "test=test_in_class"]);
        tt::none(&lines, &["tested_by", "AC-0009-09"]); // test で始まらない関数は読まない
        assert!(un.contains("ledger.py:7 の import_module"), "変数で読み込む import の未観測がありません:\n{un}");
    }

    // 字句解析：接頭辞付きの文字列・三重引用符・括弧の中の改行・\ による継続。
    #[test]
    fn lex_python() {
        let ts = lex("x = rb'import a'\ny = (1,\n 2)\nz = \"\"\"a\nb\"\"\" \\\n + 1\nclass 注文: pass\n");
        let idents: Vec<&str> = ts.iter().filter(|t| t.kind == K::Ident).map(|t| t.text.as_str()).collect();
        assert_eq!(idents, vec!["x", "y", "z", "class", "注文", "pass"]);
        let nl = ts.iter().filter(|t| t.kind == K::Newline).count();
        assert_eq!(nl, 4, "論理行の数が違います：{ts:?}");
        assert_eq!(ts.iter().find(|t| t.text == "注文").unwrap().line, 7);
    }
}

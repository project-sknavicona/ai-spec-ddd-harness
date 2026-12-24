//! Linux 向けの NetCOBOL のコード解析。字句解析で、法則に要る観測事実だけを読む。
//! 部品はプログラムのファイル。読むものは、PROGRAM-ID、定数で名前を書いた CALL、COPY（登録集）、
//! 埋め込み SQL（EXEC SQL … END-EXEC）の表の名前と操作。

use std::collections::HashMap;

use super::{Emitter, Place, Scope, Unread, digest, encoding};
use crate::fact::Fact;
use crate::gojson::Value;
use crate::spec;
use crate::util::join;

/// 注記と継続を処理した後の 1 行（元のファイルの行番号付き）。
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub n: usize,
    pub text: String,
}

/// ソースのバイト列を、コメントを除いた行の列にする。
/// 固定形式（format: fixed）では、1〜6 桁目（一連番号）と 73 桁目以降を捨て、7 桁目（標識欄）を見る：
/// 標識欄の * と / は注記行、D はデバッグ行（読まない）、- は継続行（前の行につなぐ）。
/// 桁はバイトで数える（Shift_JIS の日本語は 1 文字 2 桁）ので、文字コードの変換は桁を切った後に行う。
/// 自由形式（format: free）では、*> から行末までを注記とする（固定形式でも、*> の行内注記は除く）。
pub fn normalize(b: &[u8], enc: &str, format: &str) -> Result<Vec<Line>, String> {
    let mut out: Vec<Line> = vec![];
    for (i, rl) in b.split(|&c| c == b'\n').enumerate() {
        let mut rl = rl;
        while let Some(x) = rl.strip_suffix(b"\r") {
            rl = x;
        }
        let n = i + 1;
        let mut indicator = b' ';
        let area: &[u8] = if format == "free" {
            rl
        } else {
            if rl.len() < 7 {
                continue;
            }
            indicator = rl[6];
            &rl[7..rl.len().min(72)]
        };
        let text = encoding::decode(area, enc)?;
        if matches!(indicator, b'*' | b'/' | b'D' | b'd') {
            continue;
        }
        let text = strip_inline_comment(&text);
        if indicator == b'-'
            && let Some(last) = out.last_mut()
        {
            let mut cont = text.trim_start_matches(' ');
            let prev = last.text.trim_end_matches(' ');
            if cont.starts_with('\'') || cont.starts_with('"') {
                cont = &cont[1..]; // 継続した定数の、再開の引用符
            }
            last.text = format!("{prev}{cont}");
            continue;
        }
        out.push(Line { n, text: text.to_string() });
    }
    Ok(out)
}

/// 定数の外の *> から行末を除く。
fn strip_inline_comment(s: &str) -> &str {
    let b = s.as_bytes();
    let mut q = 0u8;
    let mut i = 0;
    while i + 1 < b.len() {
        let c = b[i];
        if q != 0 {
            if c == q {
                q = 0;
            }
        } else if c == b'\'' || c == b'"' {
            q = c;
        } else if c == b'*' && b[i + 1] == b'>' {
            return &s[..i];
        }
        i += 1;
    }
    s
}

/// 語。lit は定数（引用符で囲んだもの）か。
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub text: String,
    pub lit: bool,
    pub line: usize,
}

/// 行を語に分ける。区切りは空白・終止符（後ろが空白か行末のとき）・括弧・コンマ・セミコロン。
pub fn tokenize(lines: &[Line]) -> Vec<Token> {
    let mut out = vec![];
    let txt = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    for l in lines {
        let s = l.text.as_bytes();
        let mut i = 0;
        while i < s.len() {
            let c = s[i];
            if matches!(c, b' ' | b'\t' | b',' | b';') {
                i += 1;
            } else if c == b'\'' || c == b'"' {
                let mut j = i + 1;
                let mut b = vec![];
                while j < s.len() {
                    if s[j] == c {
                        if j + 1 < s.len() && s[j + 1] == c {
                            // 引用符の重ね書き
                            b.push(c);
                            j += 2;
                            continue;
                        }
                        break;
                    }
                    b.push(s[j]);
                    j += 1;
                }
                out.push(Token { text: txt(&b), lit: true, line: l.n });
                i = j + 1;
            } else if c == b'.' && (i + 1 == s.len() || s[i + 1] == b' ') {
                out.push(Token { text: ".".into(), lit: false, line: l.n });
                i += 1;
            } else if c == b'(' || c == b')' {
                out.push(Token { text: (c as char).to_string(), lit: false, line: l.n });
                i += 1;
            } else {
                let mut j = i;
                while j < s.len() && !b" \t,;()'\"".contains(&s[j]) && !(s[j] == b'.' && (j + 1 == s.len() || s[j + 1] == b' ')) {
                    j += 1;
                }
                out.push(Token { text: txt(&s[i..j]), lit: false, line: l.n });
                i = j;
            }
        }
    }
    out
}

fn is(t: &Token, kw: &str) -> bool {
    !t.lit && t.text.eq_ignore_ascii_case(kw)
}

struct Program {
    file: String,
    digest: String,
    place: Option<Place>,
    names: Vec<(String, usize)>,
    toks: Vec<Token>,
}

/// 検査範囲の NetCOBOL のファイルを読む。
pub fn observe(sc: &Scope, rd: &spec::Reader, tool_version: &str) -> (Vec<Fact>, Vec<Unread>) {
    let mut e = Emitter::new(sc, "netcobol", tool_version);
    let format = if rd.format.is_empty() { "fixed" } else { rd.format.as_str() };
    let mut progs: Vec<Program> = vec![];
    let mut by_name: HashMap<String, String> = HashMap::new(); // PROGRAM-ID（大文字） → ファイル
    for f in e.files(&[".cbl", ".cob", ".cobol"]) {
        let Ok(b) = std::fs::read(join(&sc.root, &f)) else {
            e.unread_add(&f, "読めない");
            continue;
        };
        let lines = match normalize(&b, &rd.encoding, format) {
            Ok(l) => l,
            Err(err) => {
                e.unread_add(&f, &format!("文字コードを読めない（{err}）"));
                continue;
            }
        };
        let mut p = Program { file: f.clone(), digest: digest(&b), place: sc.place_of(&f), names: vec![], toks: tokenize(&lines) };
        let mut i = 0;
        while i + 2 < p.toks.len() {
            if is(&p.toks[i], "PROGRAM-ID") && p.toks[i + 1].text == "." {
                p.names.push((p.toks[i + 2].text.clone(), p.toks[i + 2].line));
                by_name.insert(go_upper(&p.toks[i + 2].text), f.clone());
            }
            i += 1;
        }
        progs.push(p);
    }
    for p in &progs {
        let Some(place) = &p.place else {
            e.mapped(&p.file);
            continue;
        };
        let name = p.names.first().map(|n| n.0.as_str()).unwrap_or("");
        let ev = e.ev(&p.file, 1, &p.digest);
        if !e.unit(&p.file, place, name, ev) {
            continue;
        }
        for (n, line) in &p.names {
            let ev = e.ev(&p.file, *line, &p.digest);
            e.program(&p.file, n, place, ev);
        }
        let mut w = Walker { e: &mut e, sc, rd, format, p, by_name: &by_name };
        w.walk(&p.toks, &p.file, &p.digest, 0);
    }
    e.finish()
}

/// Go の strings.ToUpper（1 文字ずつの大文字への対応。ß のように 2 文字になるものは変えない）。
fn go_upper(s: &str) -> String {
    s.chars()
        .map(|c| {
            let mut u = c.to_uppercase();
            match (u.next(), u.next()) {
                (Some(x), None) => x,
                _ => c,
            }
        })
        .collect()
}

struct Walker<'a, 'b> {
    e: &'a mut Emitter<'b>,
    sc: &'a Scope,
    rd: &'a spec::Reader,
    format: &'a str,
    p: &'a Program,
    by_name: &'a HashMap<String, String>,
}

impl Walker<'_, '_> {
    /// 語の列から CALL・COPY・EXEC SQL を読む。file・digest は、語の出どころ（プログラムか登録集）。
    fn walk(&mut self, toks: &[Token], file: &str, digest: &str, depth: usize) {
        let unit = self.p.file.clone();
        let mut i = 0;
        while i < toks.len() {
            let t = &toks[i];
            if is(t, "CALL") && i + 1 < toks.len() {
                let target = &toks[i + 1];
                if !target.lit {
                    self.e.unread_add(&format!("{file}:{} の CALL {}", t.line, target.text), "呼び出す先を変数で渡していて、ソースから決まらない");
                    i += 1;
                    continue;
                }
                if let Some(f) = self.by_name.get(&go_upper(&target.text)) {
                    let ev = self.e.ev(file, t.line, digest);
                    self.e.rel(&unit, f, ev, vec![("via".into(), Value::str("call")), ("program".into(), Value::str(&target.text))]);
                }
            } else if is(t, "COPY") && i + 1 < toks.len() {
                let mut end = i + 1;
                while end < toks.len() && toks[end].text != "." {
                    end += 1;
                }
                self.copy(&toks[i + 1..end], t.line, file, digest, depth);
                i = end;
            } else if is(t, "EXEC") && i + 1 < toks.len() && is(&toks[i + 1], "SQL") {
                let mut end = i + 2;
                while end < toks.len() && !is(&toks[end], "END-EXEC") {
                    end += 1;
                }
                self.sql(&toks[i + 2..end], t.line, file, digest);
                i = end;
            }
            i += 1;
        }
    }

    fn copy(&mut self, args: &[Token], line: usize, file: &str, digest_s: &str, depth: usize) {
        if args.is_empty() {
            return;
        }
        let name = &args[0].text;
        // REPLACING ==a== BY ==b== ／ a BY b
        let mut reps: Vec<(String, String)> = vec![];
        for i in 1..args.len() {
            if !is(&args[i], "REPLACING") {
                continue;
            }
            let mut j = i + 1;
            while j + 2 < args.len() + 1 {
                let (from, k) = operand(args, j);
                if k >= args.len() || !is(&args[k], "BY") {
                    break;
                }
                let (to, k2) = operand(args, k + 1);
                reps.push((from, to));
                j = k2;
            }
            break;
        }
        let wher = format!("{file}:{line} の COPY {name}");
        if depth > 10 {
            self.e.unread_add(&wher, "COPY の入れ子が深すぎる");
            return;
        }
        let Some((path, b)) = self.find_copybook(name) else {
            self.e.unread_add(&wher, "登録集が copybook_paths に見つからない");
            return;
        };
        let ev = self.e.ev(file, line, digest_s);
        let unit = self.p.file.clone();
        self.e.rel(&unit, &path, ev, vec![("via".into(), Value::str("copy"))]);
        let mut lines = match normalize(&b, &self.rd.encoding, self.format) {
            Ok(l) => l,
            Err(err) => {
                self.e.unread_add(&path, &format!("文字コードを読めない（{err}）"));
                return;
            }
        };
        for l in &mut lines {
            l.text = replace(&l.text, &reps);
        }
        self.walk(&tokenize(&lines), &path, &digest(&b), depth + 1);
    }

    fn find_copybook(&self, name: &str) -> Option<(String, Vec<u8>)> {
        let exts = ["", ".cpy", ".CPY", ".cbl", ".CBL", ".cob", ".COB"];
        for d in &self.rd.copybook_paths {
            for x in exts {
                let rel = super::typescript::path_join(&[d, &format!("{name}{x}")]);
                if let Ok(b) = std::fs::read(join(&self.sc.root, &rel)) {
                    return Some((rel, b));
                }
            }
        }
        None
    }

    /// 埋め込み SQL の操作と表の名前を読む。
    fn sql(&mut self, toks: &[Token], line: usize, file: &str, digest: &str) {
        let find = |after: &str, from: usize| -> String {
            let mut i = from;
            while i + 1 < toks.len() {
                if is(&toks[i], after) {
                    return go_upper(toks[i + 1].text.trim_end_matches(','));
                }
                i += 1;
            }
            String::new()
        };
        for (i, t) in toks.iter().enumerate() {
            let (op, table) = if is(t, "SELECT") {
                ("SELECT", find("FROM", i))
            } else if is(t, "INSERT") {
                ("INSERT", find("INTO", i))
            } else if is(t, "UPDATE") && i + 1 < toks.len() {
                ("UPDATE", go_upper(&toks[i + 1].text))
            } else if is(t, "DELETE") {
                ("DELETE", find("FROM", i))
            } else {
                continue;
            };
            if !table.is_empty() {
                let ev = self.e.ev(file, line, digest);
                let unit = self.p.file.clone();
                self.e.effect(&unit, "sql", crate::vmap! {"op" => op, "table" => table}, ev);
            }
            return;
        }
    }
}

/// ==…== の擬似テキストか、1 語を読む。
fn operand(args: &[Token], i: usize) -> (String, usize) {
    if i < args.len() && args[i].text.starts_with("==") {
        let mut parts: Vec<String> = vec![];
        let first = &args[i].text[2..];
        if first.ends_with("==") && !first.is_empty() {
            return (first[..first.len() - 2].to_string(), i + 1);
        }
        if !first.is_empty() {
            parts.push(first.to_string());
        }
        for (j, a) in args.iter().enumerate().skip(i + 1) {
            let t = &a.text;
            if let Some(s) = t.strip_suffix("==") {
                if !s.is_empty() {
                    parts.push(s.to_string());
                }
                return (parts.join(" "), j + 1);
            }
            parts.push(t.clone());
        }
        return (parts.join(" "), args.len());
    }
    if i < args.len() {
        return (args[i].text.clone(), i + 1);
    }
    (String::new(), i)
}

/// REPLACING の置き換えを、語の境目を守って当てる（大文字と小文字は区別しない）。
fn replace(s: &str, reps: &[(String, String)]) -> String {
    let mut s = s.to_string();
    for (from0, to) in reps {
        if from0.is_empty() {
            continue;
        }
        let (up, from) = (go_upper(&s), go_upper(from0));
        // 大文字にしてバイトの長さが変わると位置がずれるので、Go と同じく大文字の側の位置で元の文字列を切る。
        // 長さが変わる文字（ß など）があるときは、元の文字列の境目で切れないことがあるので、そのまま置き換えない。
        if up.len() != s.len() {
            continue;
        }
        let (ub, sb) = (up.as_bytes(), s.as_bytes());
        let mut b: Vec<u8> = vec![];
        let mut last = 0;
        let mut i = 0;
        while i + from.len() <= ub.len() {
            let Some(j) = up[i..].find(&from) else { break };
            let j = j + i;
            // :TAG: の形（両端がコロン）は、語の一部を置き換える書き方として、語の境目を見ない。
            let partial = from.starts_with(':') && from.ends_with(':') && from.len() > 2;
            let before = partial || j == 0 || !word_char(ub[j - 1]);
            let after = partial || j + from.len() == ub.len() || !word_char(ub[j + from.len()]);
            if before && after {
                b.extend_from_slice(&sb[last..j]);
                b.extend_from_slice(to.as_bytes());
                last = j + from.len();
                i = last;
                continue;
            }
            i = j + 1;
            while i < ub.len() && !up.is_char_boundary(i) {
                i += 1;
            }
        }
        b.extend_from_slice(&sb[last..]);
        s = String::from_utf8_lossy(&b).into_owned();
    }
    s
}

fn word_char(c: u8) -> bool {
    c == b'-' || c == b'_' || c.is_ascii_digit() || c.is_ascii_uppercase() || c >= 0x80
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telescope::testutil as tt;

    fn sjis(s: &str) -> Vec<u8> {
        let (b, _, bad) = encoding_rs::SHIFT_JIS.encode(s);
        assert!(!bad);
        b.into_owned()
    }

    // 固定形式の 73 桁目以降は、バイトで数えて捨てる（日本語は 1 文字 2 桁）。
    #[test]
    fn normalize_fixed_columns() {
        let head = sjis("000100     DISPLAY \"請求書\".");
        let mut src = head.clone();
        src.extend_from_slice(" ".repeat(72 - head.len()).as_bytes());
        src.extend_from_slice(b"CALL 'TAIL'");
        src.extend_from_slice(b"\n000200*    CALL 'COMMENT'.\n000300     CALL 'REAL'.\n000400-    'X'.\n");
        let lines = normalize(&src, "shift_jis", "fixed").unwrap();
        let all: String = lines.iter().map(|l| format!("{}\n", l.text)).collect();
        assert!(!all.contains("TAIL") && !all.contains("COMMENT"), "73 桁目以降か注記行を読んでいます:\n{all}");
        assert!(all.contains("請求書") && all.contains("CALL 'REAL'.X'."), "読むべき行がありません（継続行を含む）:\n{all}");
    }

    #[test]
    fn replace_partial_word() {
        assert_eq!(replace("INSERT INTO :P:_HEADER", &[(":P:".into(), "INV".into())]), "INSERT INTO INV_HEADER");
        assert_eq!(replace("MOVE WS-A TO WS-AB", &[("WS-A".into(), "WS-X".into())]), "MOVE WS-X TO WS-AB");
    }

    // NetCOBOL の読み取り：プログラムのファイルを部品にし、PROGRAM-ID・定数の CALL の依存・COPY（REPLACING を当てる）・
    // 埋め込み SQL の作用・変数で呼ぶ CALL と見つからない登録集の未観測を出す。
    #[test]
    fn observe_netcobol() {
        let fixed = |body: &[&str]| -> String { body.iter().map(|l| format!("000100{l}\n")).collect() };
        let main = fixed(&[
            " IDENTIFICATION DIVISION.",
            " PROGRAM-ID. BIL001.",
            " PROCEDURE DIVISION.",
            "     COPY BILSQL REPLACING ==:T:== BY ==INVOICE==.",
            "     CALL 'BIL900' USING WS-A.",
            "     CALL WS-PROG.",
            "     COPY NOTHERE.",
            "*    CALL 'COMMENTED'.",
        ]);
        let sub = fixed(&[" IDENTIFICATION DIVISION.", " PROGRAM-ID. BIL900.", " PROCEDURE DIVISION.", "     EXEC SQL UPDATE PAYMENT SET A = 1 END-EXEC."]);
        let cpy = fixed(&["     EXEC SQL", "       SELECT A INTO :B FROM :T:_HEADER", "     END-EXEC."]);
        let root = tt::write(&[("src/cobol/BIL001.cbl", &main), ("src/cobol/BIL900.cbl", &sub), ("src/cobol/copy/BILSQL.cpy", &cpy)]);
        let sc = tt::scope(root.path(), &["src/**"], &["src/cobol/BIL0*.cbl=billing/domain", "src/cobol/BIL9*.cbl=billing/infrastructure"]);
        let rd = spec::Reader { lang: "netcobol".into(), by: "telescope".into(), copybook_paths: vec!["src/cobol/copy".into()], ..Default::default() };
        let (facts, unread) = observe(&sc, &rd, "0.1.0");
        let lines = tt::lines(&facts);
        tt::has(&lines, &["is_unit", "src/cobol/BIL001.cbl", "name=BIL001", "layer=domain"]);
        tt::has(&lines, &["declares_program", "src/cobol/BIL001.cbl.BIL001"]);
        tt::has(&lines, &["depends_on", "src/cobol/BIL001.cbl", "target=src/cobol/BIL900.cbl", "via=call", "program=BIL900", "to_layer=infrastructure"]);
        tt::has(&lines, &["depends_on", "src/cobol/BIL001.cbl", "target=src/cobol/copy/BILSQL.cpy", "via=copy"]);
        tt::has(&lines, &["sql", "src/cobol/BIL001.cbl", "op=SELECT", "table=INVOICE_HEADER"]);
        tt::has(&lines, &["sql", "src/cobol/BIL900.cbl", "op=UPDATE", "table=PAYMENT"]);
        tt::none(&lines, &["depends_on", "program=COMMENTED"]);
        let un = tt::unread(&unread).join("\n");
        assert!(un.contains("src/cobol/BIL001.cbl:6 の CALL WS-PROG：呼び出す先を変数で渡していて"), "{un}");
        assert!(un.contains("src/cobol/BIL001.cbl:7 の COPY NOTHERE：登録集が copybook_paths に見つからない"), "{un}");
    }
}

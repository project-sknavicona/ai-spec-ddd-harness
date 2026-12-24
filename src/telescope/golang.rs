//! Go のコード解析。字句解析（clex）と、宣言の並びだけを見る小さな構文解析で、法則に要る観測事実だけを読む。
//! Go 版は標準ライブラリの go/parser を使う。ここでは同じ観測事実（パッケージ・型の宣言・import・テスト関数と
//! その doc コメント）を出すのに要る範囲だけを読む。関数の中身の文法は確かめない。
//! 加えて、リポジトリの外（標準ライブラリ・外のモジュール）への import と、別のパッケージの型の参照（パッケージ名.型名）を読む。
//! 型の参照は、関数の中も含めて語の並び（名前 . 名前）だけで見つける。名前が import の名前と同じ変数で隠れていても区別しない。

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use regex::Regex;

use super::clex::{self, Kind, Token};
use super::{Place, RE_AC, Scope, Unread, digest};
use crate::fact::{self, Evidence, Fact};
use crate::gojson::Value;
use crate::util::{dir, join};
use crate::vmap;

/// テスト関数の名前に書く形（Go の名前に - は使えないので _ で区切る。例：TestAC_0012_01_割引）。
/// Go の名前は大文字で書くので、大文字と小文字を区別する（Go 版と同じ）。
static RE_AC_NAME_GO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"AC_?([0-9]{4,})_([0-9]{2,})").unwrap());

/// 検査範囲の Go のファイルを読んで観測事実を作る。
pub fn observe(sc: &Scope, tool_version: &str) -> (Vec<Fact>, Vec<Unread>) {
    let mut o = Observer {
        sc,
        ver: format!("go-telescope@{tool_version}"),
        module: String::new(),
        facts: vec![],
        unread: vec![],
        pkg_place: HashMap::new(),
        pkg_name: HashMap::new(),
        pkg_types: HashMap::new(),
        imports: vec![],
        refs: vec![],
    };
    o.load_module();
    let files: Vec<&String> = sc.files.iter().filter(|f| f.ends_with(".go")).collect();
    let mut unmapped: BTreeMap<String, usize> = BTreeMap::new();
    for f in files {
        if sc.place_of(f).is_some() {
            o.file(f, true);
        } else if f.ends_with("_test.go") {
            // テストは、コンテキストに属さない場所（例：test/cobol/）に置いてもよい。受入基準との結び付きだけを読む。
            o.file(f, false);
        } else {
            *unmapped.entry(dir(f)).or_default() += 1;
        }
    }
    for (d, n) in &unmapped {
        o.unread.push(Unread { what: format!("{d} の Go のコード（{n} ファイル）"), reason: "コンテキストの対応が無い（field.yaml の code.contexts）".into() });
    }
    o.resolve_relations();
    fact::sort(&mut o.facts);
    (o.facts, o.unread)
}

struct Observer<'a> {
    sc: &'a Scope,
    ver: String,
    /// go.mod の module のパス
    module: String,
    facts: Vec<Fact>,
    unread: Vec<Unread>,
    /// パッケージのフォルダー → コンテキストと層
    pkg_place: HashMap<String, Place>,
    /// パッケージのフォルダー → package の名前
    pkg_name: HashMap<String, String>,
    /// パッケージのフォルダー → トップレベルで宣言した型の名前
    pkg_types: HashMap<String, std::collections::HashSet<String>>,
    imports: Vec<PendingImport>,
    refs: Vec<PendingRefs>,
}

struct PendingImport {
    from: String,
    target: String,
    file: String,
    line: usize,
    digest: String,
}

/// 1 つのファイルの、別のパッケージの名前の参照（後で、import と型の宣言から型の参照に直す）。
struct PendingRefs {
    from: String,
    file: String,
    digest: String,
    /// （名前を付けた import の名前、パス）
    imports: Vec<(String, String)>,
    /// （パッケージの名前、参照した名前、行）
    refs: Vec<(String, String, usize)>,
}

impl Observer<'_> {
    fn load_module(&mut self) {
        let Ok(b) = std::fs::read(join(&self.sc.root, "go.mod")) else { return };
        let s = String::from_utf8_lossy(&b);
        let s = s.strip_prefix('\u{feff}').unwrap_or(&s);
        let mut block = false;
        for line in s.lines() {
            // 行末のコメントと、括弧の形（module ( … )）も読む
            let line = line.split("//").next().unwrap_or("").trim();
            if block && !line.is_empty() {
                self.module = line.trim_matches(['"', '`']).to_string();
                return;
            }
            if let Some(rest) = line.strip_prefix("module").filter(|r| r.starts_with([' ', '\t', '(', '"', '`'])) {
                let rest = rest.trim();
                if rest == "(" {
                    block = true;
                    continue;
                }
                self.module = rest.trim_matches(['"', '`']).to_string();
                return;
            }
        }
    }

    fn ev(&self, file: &str, line: usize, digest: &str) -> Evidence {
        Evidence { origin: fact::ORIGIN_TELESCOPE.into(), source: format!("{file}:{line}"), digest: digest.into(), observer: self.ver.clone() }
    }

    fn file(&mut self, rel: &str, mapped: bool) {
        let Ok(b) = std::fs::read(join(&self.sc.root, rel)) else {
            self.unread.push(Unread { what: rel.into(), reason: "読めない".into() });
            return;
        };
        let Some(f) = std::str::from_utf8(&b).ok().and_then(parse) else {
            self.unread.push(Unread { what: rel.into(), reason: "Go の構文として読めない".into() });
            return;
        };
        let dg = digest(&b);
        let place = self.sc.place_of(rel).unwrap_or_default();
        let d = dir(rel);
        let is_test = rel.ends_with("_test.go");

        if !mapped {
            self.tests(&f, rel, &dg);
            return;
        }
        match self.pkg_place.get(&d) {
            None => {
                self.pkg_place.insert(d.clone(), place.clone());
                self.pkg_name.insert(d.clone(), f.package.0.clone());
                let v = vmap! {"lang" => "go", "name" => f.package.0, "context" => place.context, "layer" => place.layer};
                let ev = self.ev(rel, f.package.1, &dg);
                self.facts.push(Fact::new("component", "code", &d, "is_package", v, ev));
            }
            Some(prev) if *prev != place => {
                self.unread.push(Unread { what: rel.into(), reason: format!("同じパッケージ {d} の中で、コンテキストか層の対応が違う") });
                return;
            }
            Some(_) => {}
        }

        if !is_test {
            for im in &f.imports {
                self.imports.push(PendingImport { from: d.clone(), target: im.path.clone(), file: rel.into(), line: im.line, digest: dg.clone() });
            }
            if !f.refs.is_empty() {
                let imports = f.imports.iter().map(|im| (im.name.clone(), im.path.clone())).collect();
                self.refs.push(PendingRefs { from: d.clone(), file: rel.into(), digest: dg.clone(), imports, refs: f.refs.clone() });
            }
            for (name, _) in &f.types {
                self.pkg_types.entry(d.clone()).or_default().insert(name.clone());
            }
            for (name, line) in &f.types {
                let v = vmap! {"name" => name.as_str(), "context" => place.context, "layer" => place.layer};
                let ev = self.ev(rel, *line, &dg);
                self.facts.push(Fact::new("component", "code", &format!("{d}.{name}"), "declares_type", v, ev));
                let src = String::from_utf8_lossy(&b);
                self.facts.extend(super::type_field_facts("go", &d, name, &src, *line, rel, &dg, &self.ver));
            }
            return;
        }
        self.tests(&f, rel, &dg);
    }

    /// テスト関数と、それが確かめる受入基準の ID を読む。
    fn tests(&mut self, f: &GoFile, rel: &str, dg: &str) {
        for fd in &f.funcs {
            if fd.recv || !fd.name.starts_with("Test") {
                continue;
            }
            let mut ids = std::collections::BTreeSet::new();
            for m in RE_AC.find_iter(&fd.doc) {
                ids.insert(crate::spec::id_core(m.as_str()).to_string());
            }
            for m in RE_AC_NAME_GO.captures_iter(&fd.name) {
                ids.insert(format!("AC-{}-{}", &m[1], &m[2]));
            }
            for id in ids {
                let v = vmap! {"test" => fd.name, "file" => rel, "lang" => "go"};
                let ev = self.ev(rel, fd.line, dg);
                self.facts.push(Fact::new("trace", "test", &id, "tested_by", v, ev));
            }
        }
    }

    /// import の行き先を決めて、依存の観測事実を作る。
    /// リポジトリの中のパッケージへの import は depends_on（ファイルごとに 1 つ。出典は import の行）。
    /// 標準ライブラリや外のモジュールへの import は imports_external（法則は使わず、laws.yaml で禁じるのに使う）。
    fn resolve_relations(&mut self) {
        if self.module.is_empty() {
            if !self.imports.is_empty() {
                self.unread.push(Unread { what: "Go の import の行き先".into(), reason: "go.mod が無く、リポジトリの中のパッケージを特定できない".into() });
            }
            return;
        }
        let mut seen = std::collections::HashSet::new();
        let imports = std::mem::take(&mut self.imports);
        for im in imports {
            let from = self.pkg_place.get(&im.from).cloned().unwrap_or_default();
            let Some(target) = self.in_module(&im.target) else {
                if !seen.insert(format!("{}→{}", im.file, im.target)) {
                    continue;
                }
                let kv: Vec<(String, Value)> = vec![
                    ("target".into(), Value::str(&im.target)),
                    ("from_context".into(), Value::str(&from.context)),
                    ("from_layer".into(), Value::str(&from.layer)),
                ];
                let ev = self.ev(&im.file, im.line, &im.digest);
                self.facts.push(Fact::new("relation", "dependency", &im.from, "imports_external", Value::map(kv), ev));
                continue;
            };
            if !seen.insert(format!("{}→{target}", im.file)) {
                continue;
            }
            let mut kv: Vec<(String, Value)> = vec![
                ("target".into(), Value::str(&target)),
                ("from_context".into(), Value::str(&from.context)),
                ("from_layer".into(), Value::str(&from.layer)),
            ];
            if let Some(to) = self.pkg_place.get(&target) {
                kv.push(("to_context".into(), Value::str(&to.context)));
                kv.push(("to_layer".into(), Value::str(&to.layer)));
            }
            let ev = self.ev(&im.file, im.line, &im.digest);
            self.facts.push(Fact::new("relation", "dependency", &im.from, "depends_on", Value::map(kv), ev));
        }
        self.resolve_type_refs();
    }

    /// import のパスが go.mod の module の下なら、リポジトリの中のフォルダー（根なら .）を返す。
    fn in_module(&self, path: &str) -> Option<String> {
        if path != self.module && !path.starts_with(&format!("{}/", self.module)) {
            return None;
        }
        let t = path.strip_prefix(&self.module).unwrap_or(path);
        let t = t.strip_prefix('/').unwrap_or(t);
        Some(if t.is_empty() { ".".into() } else { t.to_string() })
    }

    /// パッケージ名.名前 の参照のうち、リポジトリの中のパッケージの型に当たるものを、型の参照（uses_type）にする。
    /// ファイルと型の組ごとに 1 つ。出典は、そのファイルで最初に参照した行。
    fn resolve_type_refs(&mut self) {
        let refs = std::mem::take(&mut self.refs);
        let mut seen = std::collections::HashSet::new();
        for r in refs {
            // このファイルで使える名前 → パッケージのフォルダー
            let mut names: HashMap<String, String> = HashMap::new();
            for (name, path) in &r.imports {
                let Some(dir) = self.in_module(path) else { continue };
                let n = if name.is_empty() { self.pkg_name.get(&dir).cloned().unwrap_or_default() } else { name.clone() };
                if n.is_empty() || n == "_" || n == "." {
                    continue;
                }
                names.insert(n, dir);
            }
            let from = self.pkg_place.get(&r.from).cloned().unwrap_or_default();
            for (q, name, line) in &r.refs {
                let Some(dir) = names.get(q) else { continue };
                if !self.pkg_types.get(dir).is_some_and(|ts| ts.contains(name)) {
                    continue;
                }
                let target = format!("{dir}.{name}");
                if !seen.insert(format!("{}→{target}", r.file)) {
                    continue;
                }
                let mut kv: Vec<(String, Value)> = vec![
                    ("target".into(), Value::str(&target)),
                    ("type".into(), Value::str(name)),
                    ("from_context".into(), Value::str(&from.context)),
                    ("from_layer".into(), Value::str(&from.layer)),
                ];
                if let Some(to) = self.pkg_place.get(dir) {
                    kv.push(("to_context".into(), Value::str(&to.context)));
                    kv.push(("to_layer".into(), Value::str(&to.layer)));
                }
                let ev = self.ev(&r.file, *line, &r.digest);
                self.facts.push(Fact::new("relation", "dependency", &r.from, "uses_type", Value::map(kv), ev));
            }
        }
    }
}

/// 読んだ Go のファイルのうち、観測事実に要るところ。
#[derive(Debug, Default)]
struct GoFile {
    /// パッケージの名前と、その行
    package: (String, usize),
    imports: Vec<GoImport>,
    /// トップレベルの型の宣言の名前と、その行
    types: Vec<(String, usize)>,
    funcs: Vec<FuncDecl>,
    /// 名前 . 名前 の並び（パッケージ名.型名 の候補）と、その行。a.b.c の b.c は含めない
    refs: Vec<(String, String, usize)>,
}

/// import の 1 つ。
#[derive(Debug)]
struct GoImport {
    /// import のパス
    path: String,
    /// 名前を付けた import の名前（_ や . を含む）。付けていなければ空
    name: String,
    /// 行（名前を付けた import は名前の行）
    line: usize,
}

#[derive(Debug)]
struct FuncDecl {
    name: String,
    /// メソッド（受け手がある）か
    recv: bool,
    /// func の語の行
    line: usize,
    /// 関数の直前の doc コメント（go/ast の Doc に当たる）
    doc: String,
}

/// Go の自動のセミコロン：行の最後の語がこれらなら、改行の位置に ; を入れる。
fn ends_statement(t: &Token, prev: Option<&Token>) -> bool {
    match t.kind {
        Kind::Ident => !matches!(
            t.text.as_str(),
            "package" | "import" | "func" | "type" | "var" | "const" | "struct" | "interface" | "map" | "chan" | "if" | "else" | "for" | "switch" | "select" | "case" | "default" | "go" | "defer" | "range" | "goto"
        ),
        Kind::String | Kind::Number => true,
        Kind::Punct => match t.text.as_str() {
            ")" | "]" | "}" => true,
            "+" | "-" => prev.is_some_and(|p| p.kind == Kind::Punct && p.text == t.text && p.line == t.line),
            _ => false,
        },
        _ => false,
    }
}

fn end_line(t: &Token) -> usize {
    t.line + t.text.matches('\n').count()
}

/// 語の列を構文として読む。読めなければ None（go/parser の失敗に当たる）。
fn parse(src: &str) -> Option<GoFile> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let all = clex::lex(src, clex::Options { raw_strings: true, ..Default::default() });
    // コードの語に、自動のセミコロンを足す。idx は all の中の位置（doc コメントを探すため）。
    let mut code: Vec<(Token, usize)> = vec![];
    let mut newline_pending = false;
    for (k, t) in all.iter().enumerate() {
        if t.kind == Kind::Comment {
            if t.text.contains('\n') {
                newline_pending = true;
            }
            continue;
        }
        if let Some((last, _)) = code.last() {
            let prev = code.len().checked_sub(2).map(|i| &code[i].0);
            if (newline_pending || end_line(last) < t.line) && ends_statement(last, prev) {
                let l = end_line(last);
                code.push((Token::new(Kind::Punct, ";", l), usize::MAX));
            }
        }
        newline_pending = false;
        code.push((t.clone(), k));
    }
    if let Some((last, _)) = code.last()
        && last.text != ";"
    {
        let l = end_line(last);
        code.push((Token::new(Kind::Punct, ";", l), usize::MAX));
    }

    let mut f = GoFile::default();
    let mut i = 0;
    // 文字列の中身が ( や ; でも、括弧や区切りと取り違えないように、語と記号だけを見る
    let at = |i: usize| code.get(i).filter(|x| matches!(x.0.kind, Kind::Ident | Kind::Punct)).map(|x| x.0.text.as_str()).unwrap_or("");
    // package 名前 ;
    if at(0) != "package" || code.get(1).is_none_or(|x| x.0.kind != Kind::Ident) || at(2) != ";" {
        return None;
    }
    f.package = (code[1].0.text.clone(), code[1].0.line);
    i += 3;
    while i < code.len() {
        let t = &code[i].0;
        if t.text == ";" {
            i += 1;
            continue;
        }
        if t.kind != Kind::Ident {
            return None;
        }
        match t.text.as_str() {
            "import" => {
                if at(i + 1) == "(" {
                    i += 2;
                    while at(i) != ")" {
                        if i >= code.len() {
                            return None;
                        }
                        if at(i) == ";" {
                            i += 1;
                            continue;
                        }
                        i = import_spec(&code, i, &mut f)?;
                    }
                    i += 1;
                } else {
                    i = import_spec(&code, i + 1, &mut f)?;
                }
            }
            "type" => {
                if at(i + 1) == "(" {
                    i += 2;
                    loop {
                        match at(i) {
                            ")" => break,
                            ";" => i += 1,
                            _ => {
                                let n = code.get(i)?;
                                if n.0.kind != Kind::Ident {
                                    return None;
                                }
                                f.types.push((n.0.text.clone(), n.0.line));
                                i = skip_spec(&code, i + 1, true)?;
                            }
                        }
                    }
                    i += 1;
                } else {
                    let n = code.get(i + 1)?;
                    if n.0.kind != Kind::Ident {
                        return None;
                    }
                    f.types.push((n.0.text.clone(), n.0.line));
                    i = skip_spec(&code, i + 2, false)?;
                }
            }
            "func" => {
                let line = t.line;
                let fidx = code[i].1;
                let mut j = i + 1;
                let recv = at(j) == "(";
                if recv {
                    j = skip_group(&code, j)?;
                }
                let n = code.get(j)?;
                if n.0.kind != Kind::Ident {
                    return None;
                }
                f.funcs.push(FuncDecl { name: n.0.text.clone(), recv, line, doc: doc_comment(&all, fidx) });
                i = skip_spec(&code, j + 1, false)?;
            }
            "var" | "const" => {
                if at(i + 1) == "(" {
                    i = skip_group(&code, i + 1)?;
                } else {
                    i = skip_spec(&code, i + 1, false)?;
                }
            }
            _ => return None,
        }
    }
    f.refs = selector_refs(&code);
    Some(f)
}

/// 名前 . 名前 の並びを集める（import の宣言の中は、名前 . 名前 の並びにならないので含まれない）。
/// 前に . がある名前（a.b.c の b）は、パッケージの名前ではないので飛ばす。
fn selector_refs(code: &[(Token, usize)]) -> Vec<(String, String, usize)> {
    let is = |j: usize, kind: Kind, text: Option<&str>| code.get(j).is_some_and(|x| x.0.kind == kind && text.is_none_or(|t| x.0.text == t));
    let mut out = vec![];
    for j in 0..code.len() {
        if !is(j, Kind::Ident, None) || !is(j + 1, Kind::Punct, Some(".")) || !is(j + 2, Kind::Ident, None) {
            continue;
        }
        if j > 0 && is(j - 1, Kind::Punct, Some(".")) {
            continue;
        }
        out.push((code[j].0.text.clone(), code[j + 2].0.text.clone(), code[j + 2].0.line));
    }
    out
}

/// import の 1 つ（[名前] "パス"）を読み、次の位置を返す。
fn import_spec(code: &[(Token, usize)], mut i: usize, f: &mut GoFile) -> Option<usize> {
    let first = &code.get(i)?.0;
    let mut line = first.line;
    let named = first.kind == Kind::Ident || first.text == ".";
    if named {
        i += 1;
    }
    let p = &code.get(i)?.0;
    if p.kind != Kind::String {
        return None;
    }
    if !named {
        line = p.line;
    }
    let name = if named { first.text.clone() } else { String::new() };
    f.imports.push(GoImport { path: p.text.clone(), name, line });
    i += 1;
    match code.get(i).map(|x| x.0.text.as_str()) {
        Some(";") => Some(i + 1),
        Some(")") => Some(i),
        _ => None,
    }
}

/// 括弧の組（( か [ か { で始まる）を飛ばし、閉じた次の位置を返す。対応が合わなければ None。
fn skip_group(code: &[(Token, usize)], i: usize) -> Option<usize> {
    let mut stack: Vec<&str> = vec![];
    let mut j = i;
    while j < code.len() {
        let t = &code[j].0;
        if t.kind == Kind::Punct {
            match t.text.as_str() {
                "(" | "[" | "{" => stack.push(close_of(&t.text)),
                ")" | "]" | "}" => {
                    if stack.pop()? != t.text {
                        return None;
                    }
                    if stack.is_empty() {
                        return Some(j + 1);
                    }
                }
                _ => {}
            }
        }
        j += 1;
    }
    None
}

fn close_of(open: &str) -> &'static str {
    match open {
        "(" => ")",
        "[" => "]",
        _ => "}",
    }
}

/// 宣言の残りを、括弧の外の ; まで飛ばし、その次の位置を返す。
/// in_group なら、括弧の外の ) （グループの終わり）でも止まり、その位置を返す。
fn skip_spec(code: &[(Token, usize)], mut i: usize, in_group: bool) -> Option<usize> {
    let mut stack: Vec<&str> = vec![];
    while i < code.len() {
        let t = &code[i].0;
        if t.kind == Kind::Punct {
            match t.text.as_str() {
                "(" | "[" | "{" => stack.push(close_of(&t.text)),
                ")" | "]" | "}" => {
                    if stack.is_empty() {
                        return if in_group && t.text == ")" { Some(i) } else { None };
                    }
                    if stack.pop()? != t.text {
                        return None;
                    }
                }
                ";" if stack.is_empty() => return Some(i + 1),
                _ => {}
            }
        }
        i += 1;
    }
    if stack.is_empty() && !in_group { Some(i) } else { None }
}

/// func の語の直前のコメントのうち、go/parser が doc コメント（lead comment）にするものを返す。
/// コメントのまとまり（間に空の行が無いもの）の最後が、func の直前の行で終わっていれば doc コメント。
/// 前の語と同じ行にあるコメントは、前の語の行末コメントなので含めない。
fn doc_comment(all: &[Token], fidx: usize) -> String {
    let mut start = fidx;
    while start > 0 && all[start - 1].kind == Kind::Comment {
        start -= 1;
    }
    let prev_line = if start > 0 { Some(end_line(&all[start - 1])) } else { None };
    let comments = &all[start..fidx];
    let mut k = 0;
    // 前の語と同じ行で始まるコメントのまとまり（行末コメント）を飛ばす
    if let Some(pl) = prev_line
        && comments.first().is_some_and(|c| c.line == pl)
    {
        let mut endl = pl;
        while k < comments.len() && comments[k].line <= endl {
            endl = end_line(&comments[k]);
            k += 1;
        }
    }
    // 残りをまとまりに分け、最後のまとまりを見る
    let mut groups: Vec<(usize, usize)> = vec![]; // [始め, 終わり)
    while k < comments.len() {
        let s = k;
        let mut endl = end_line(&comments[k]);
        k += 1;
        while k < comments.len() && comments[k].line <= endl + 1 {
            endl = end_line(&comments[k]);
            k += 1;
        }
        groups.push((s, k));
    }
    let Some(&(s, e)) = groups.last() else { return String::new() };
    if end_line(&comments[e - 1]) + 1 != all[fidx].line {
        return String::new();
    }
    comments[s..e].iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telescope::testutil as tt;

    // Go の読み取り：パッケージを部品にし、型の宣言・リポジトリの中への import の依存・テストと受入基準の結び付き・
    // 構文として読めないファイルの未観測を出す。
    #[test]
    fn observe_go() {
        let root = tt::write(&[
            ("go.mod", "module example.com/shop\n\ngo 1.22\n"),
            (
                "src/ordering/domain/order.go",
                r#"package domain

import (
	"fmt"
	infra "example.com/shop/src/ordering/infrastructure"
)

type Order struct{ repo infra.Repo }
type Money int64

func (o Order) String() string { return fmt.Sprint(o.repo) }
"#,
            ),
            ("src/ordering/infrastructure/repo.go", "package infrastructure\n\ntype Repo struct{}\n"),
            (
                "src/ordering/domain/order_test.go",
                r#"package domain

import "testing"

// AC-0001-01 と AC-0001-02
func TestOrder(t *testing.T) {}

func TestAC_0001_03_Rounding(t *testing.T) {}

func helper() {} // AC-0009-09
"#,
            ),
            ("src/broken/x.go", "package x\nfunc {\n"),
        ]);
        let sc = tt::scope(
            root.path(),
            &["src/**"],
            &["src/ordering/domain/**=ordering/domain", "src/ordering/infrastructure/**=ordering/infrastructure", "src/broken/**=x/domain"],
        );
        let (facts, unread) = observe(&sc, "0.1.0");
        let lines = tt::lines(&facts);
        tt::has(&lines, &["is_package", "src/ordering/domain", "layer=domain"]);
        tt::has(&lines, &["declares_type", "src/ordering/domain.Order"]);
        tt::has(&lines, &["declares_type", "src/ordering/domain.Money"]);
        tt::has(&lines, &["depends_on", "src/ordering/domain", "target=src/ordering/infrastructure", "to_layer=infrastructure"]);
        tt::none(&lines, &["depends_on", "target=fmt"]); // 標準ライブラリは depends_on にしない
        tt::has(&lines, &["imports_external", "src/ordering/domain", "target=fmt", "from_layer=domain"]);
        tt::none(&lines, &["imports_external", "target=testing"]); // テストのファイルの import は読まない
        tt::has(&lines, &["tested_by", "AC-0001-01", "test=TestOrder"]);
        tt::has(&lines, &["tested_by", "AC-0001-02", "test=TestOrder"]);
        tt::has(&lines, &["tested_by", "AC-0001-03", "test=TestAC_0001_03_Rounding"]);
        tt::none(&lines, &["tested_by", "AC-0009-09"]); // Test で始まらない関数は読まない
        let un = tt::unread(&unread).join("\n");
        assert!(un.contains("src/broken/x.go：Go の構文として読めない"), "読めないファイルの未観測がありません:\n{un}");
    }

    // 型のグループ・ジェネリクス・名前付きの import・生の文字列・doc コメントの決まり。
    #[test]
    fn parse_go_decls() {
        let src = r#"package a

import (
	. "x/dot"
	_ "x/blank"
	alias "x/alias"
)
import "x/single"

var s = `type NotAType int
func TestNot(t *T) {}`

type (
	A struct {
		f int
	}
	B[T any] interface{ M() T }
	C = int
)

const (
	K = iota
)

func (b B) Method() {}

var x = 1 // AC-0009-01 は行末コメント
// AC-0001-01
//
// AC-0001-02
func TestDoc(t *T) {
	type Inner int
}

// AC-0009-02 は空の行で離れている

func TestFar(t *T) {}

/* AC-0001-03
   複数行 */
func TestBlock[T any](t *T) {}
"#;
        let f = parse(src).expect("読めるはず");
        assert_eq!(f.package, ("a".to_string(), 1));
        let imps: Vec<(&str, &str, usize)> = f.imports.iter().map(|im| (im.path.as_str(), im.name.as_str(), im.line)).collect();
        assert_eq!(imps, vec![("x/dot", ".", 4), ("x/blank", "_", 5), ("x/alias", "alias", 6), ("x/single", "", 8)]);
        let types: Vec<(&str, usize)> = f.types.iter().map(|(n, l)| (n.as_str(), *l)).collect();
        assert_eq!(types, vec![("A", 14), ("B", 17), ("C", 18)]);
        let funcs: Vec<(&str, bool, usize)> = f.funcs.iter().map(|d| (d.name.as_str(), d.recv, d.line)).collect();
        assert_eq!(funcs, vec![("Method", true, 25), ("TestDoc", false, 31), ("TestFar", false, 37), ("TestBlock", false, 41)]);
        assert_eq!(f.funcs[1].doc, " AC-0001-01\n\n AC-0001-02");
        assert_eq!(f.funcs[2].doc, "");
        assert!(f.funcs[3].doc.contains("AC-0001-03"));
    }

    #[test]
    fn parse_go_errors() {
        for src in ["package x\nfunc {\n", "x := 1\n", "package x\ntype A struct {\n", "package x\nfunc f() { ) }\n", "package x\nfoo()\n"] {
            assert!(parse(src).is_none(), "{src:?} を読めてしまいます");
        }
        assert!(parse("package x\n").is_some());
    }

    // 依存はファイルごとに出す。別のパッケージの型の参照（パッケージ名.型名）を、関数の中も含めて読む。
    #[test]
    fn observe_go_type_refs() {
        let root = tt::write(&[
            ("go.mod", "module example.com/shop\n\ngo 1.22\n"),
            ("src/payment/domain/money.go", "package domain\n\ntype Money int64\n\nfunc Zero() Money { return 0 }\n"),
            ("src/payment/domain/card.go", "package domain\n\ntype Card struct{}\n"),
            (
                "src/ordering/application/a.go",
                r#"package application

import (
	"os/exec"

	pay "example.com/shop/src/payment/domain"
)

func Total() pay.Money {
	var m pay.Money
	_ = pay.Zero()
	_ = exec.Command("x")
	return m
}
"#,
            ),
            (
                "src/ordering/application/b.go",
                r#"package application

import "example.com/shop/src/payment/domain"

type holder struct{ c domain.Card }

func f(h holder) { _ = h.c.domain.Money }
"#,
            ),
        ]);
        let sc = tt::scope(root.path(), &["src/**"], &["src/ordering/**=ordering/application", "src/payment/**=payment/domain"]);
        let (facts, _) = observe(&sc, "0.1.0");
        // 出典（ファイル:行）も比べるため、行の頭に出典を足す
        let mut lines: Vec<String> = facts
            .iter()
            .map(|f| {
                let one = tt::lines(std::slice::from_ref(f)).remove(0);
                format!("{} {}", f.content.evidence.source, one)
            })
            .collect();
        lines.sort();
        // ファイルごとに 1 つずつ
        tt::has(&lines, &["depends_on", "src/ordering/application/a.go:6", "target=src/payment/domain"]);
        tt::has(&lines, &["depends_on", "src/ordering/application/b.go:3", "target=src/payment/domain"]);
        tt::has(&lines, &["imports_external", "src/ordering/application/a.go:4", "target=os/exec", "from_context=ordering"]);
        // 型の参照：ファイルと型の組ごとに、最初の行
        tt::has(&lines, &["uses_type", "src/ordering/application/a.go:9", "target=src/payment/domain.Money", "type=Money", "to_context=payment"]);
        tt::has(&lines, &["uses_type", "src/ordering/application/b.go:5", "target=src/payment/domain.Card", "from_context=ordering"]);
        tt::none(&lines, &["uses_type", "type=Zero"]); // 関数は型ではない
        // b.go の h.c.domain.Money は a.b.c の b.c なので数えない。Money の参照は a.go の 1 つだけ
        assert_eq!(lines.iter().filter(|l| l.contains("uses_type") && l.contains("type=Money")).count(), 1, "{lines:#?}");
    }

    // go.mod が無いと、import の行き先を決められない。
    #[test]
    fn no_go_mod() {
        let root = tt::write(&[("src/a/a.go", "package a\n\nimport \"example.com/b\"\n")]);
        let sc = tt::scope(root.path(), &["src/**"], &["src/a/**=a/domain"]);
        let (_, unread) = observe(&sc, "0.1.0");
        assert_eq!(tt::unread(&unread), vec!["Go の import の行き先：go.mod が無く、リポジトリの中のパッケージを特定できない"]);
    }
}

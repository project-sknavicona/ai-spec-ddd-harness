//! TypeScript のコード解析。字句解析で、法則に要る観測事実だけを読む。
//! 部品はファイル（モジュール）。import・export … from・require・import(…) を依存として読み、
//! tsconfig.json の baseUrl と paths（パスの別名）を解決する。

use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use super::clex::{self, Kind, Token};
use super::{Emitter, Scope, Unread, ac_ids};
use crate::fact::Fact;
use crate::gojson::{self, Value};
use crate::spec;
use crate::util::{base, join};

const EXTS: &[&str] = &[".ts", ".tsx", ".mts", ".cts"];

/// 検査範囲の TypeScript のファイルを読む。
pub fn observe(sc: &Scope, rd: &spec::Reader, tool_version: &str) -> (Vec<Fact>, Vec<Unread>) {
    let mut e = Emitter::new(sc, "typescript", tool_version);
    let mut all: Vec<&str> = EXTS.to_vec();
    all.push(".vue");
    let files = e.files(&all);
    let exists: HashSet<String> = sc.files.iter().cloned().collect();
    let cfg = load_tsconfig(sc, &rd.tsconfig, &mut e);
    let r = Resolver { exists, cfg };
    for f in files {
        let Some((mut src, digest)) = e.read(&f, &rd.encoding) else { continue };
        if f.ends_with(".vue") {
            src = vue_script(&src);
        }
        let toks = clex::lex(&src, clex::Options { templates: true, regex: true, ..Default::default() });
        let test = is_test_file(&f);
        let Some(place) = sc.place_of(&f) else {
            if test {
                tests(&mut e, &f, &digest, &toks);
            } else {
                e.mapped(&f);
            }
            continue;
        };
        let ev = e.ev(&f, 1, &digest);
        if !e.unit(&f, &place, base(&f), ev) {
            continue;
        }
        if test {
            tests(&mut e, &f, &digest, &toks);
            continue;
        }
        let code = clex::code(&toks);
        for i in 0..code.len() {
            let t = &code[i];
            if t.kind != Kind::Ident || (i > 0 && code[i - 1].text == ".") {
                continue;
            }
            match t.text.as_str() {
                "class" | "interface" | "enum" | "type" => {
                    if i + 1 < code.len()
                        && code[i + 1].kind == Kind::Ident
                        && (t.text != "type" || (i + 2 < code.len() && (code[i + 2].text == "=" || code[i + 2].text == "<")))
                    {
                        let ev = e.ev(&f, code[i + 1].line, &digest);
                        e.type_decl(&f, &code[i + 1].text, &place, ev);
                        e.type_fields(&f, &code[i + 1].text, &src, code[i + 1].line, &f, &digest);
                    }
                }
                "import" | "export" => {
                    // import … from 'x' ／ import 'x' ／ export … from 'x'。文の終わり（; か、次の import・export）までに from か文字列を探す。
                    if t.text == "import" && i + 1 < code.len() && code[i + 1].text == "(" {
                        dynamic_import(&mut e, &r, &f, &digest, &code, i);
                        continue;
                    }
                    for j in i + 1..code.len() {
                        if code[j].text == ";"
                            || (j > i + 1 && code[j].kind == Kind::Ident && (code[j].text == "import" || code[j].text == "export") && code[j - 1].text != ".")
                        {
                            break;
                        }
                        if code[j].kind == Kind::String && (j == i + 1 || code[j - 1].text == "from") {
                            rel(&mut e, &r, &f, &digest, &code[j].text, code[j].line);
                            break;
                        }
                    }
                }
                "require" if i + 2 < code.len() && code[i + 1].text == "(" => {
                    // require('x') だけを読む。require('./' + name) のように式なら、読み込む先は決まらない
                    if code[i + 2].kind == Kind::String && i + 3 < code.len() && code[i + 3].text == ")" {
                        rel(&mut e, &r, &f, &digest, &code[i + 2].text, code[i + 2].line);
                    } else {
                        e.unread_add(&format!("{f}:{} の require", t.line), "読み込む先が変数で、ソースから決まらない");
                    }
                }
                _ => {}
            }
        }
    }
    e.finish()
}

fn dynamic_import(e: &mut Emitter, r: &Resolver, f: &str, digest: &str, code: &[Token], i: usize) {
    if i + 2 < code.len() && code[i + 2].kind == Kind::String && i + 3 < code.len() && code[i + 3].text == ")" {
        rel(e, r, f, digest, &code[i + 2].text, code[i + 2].line);
        return;
    }
    e.unread_add(&format!("{f}:{} の import(…)", code[i].line), "読み込む先が変数で、ソースから決まらない");
}

fn rel(e: &mut Emitter, r: &Resolver, f: &str, digest: &str, s: &str, line: usize) {
    let (target, why) = r.resolve(f, s);
    if !why.is_empty() {
        e.unread_add(&format!("{f}:{line} の import {s}"), &why);
        return;
    }
    if !target.is_empty() {
        let ev = e.ev(f, line, digest);
        e.rel(f, &target, ev, vec![]);
    }
}

struct Tsconfig {
    base_url: String,
    /// Go は map を順不同で回すが、ここでは名前の順に見る（同じ入力なら同じ結果にするため）。
    paths: BTreeMap<String, Vec<String>>,
    dir: String,
}

static RE_TRAILING_COMMA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r",(\s*[}\]])").unwrap());

fn load_tsconfig(sc: &Scope, rel: &str, e: &mut Emitter) -> Option<Tsconfig> {
    let rel = if rel.is_empty() { "tsconfig.json" } else { rel };
    let b = std::fs::read(join(&sc.root, rel)).ok()?;
    // tsconfig.json はコメントと末尾のカンマを許すので、取り除いてから読む。
    let mut sb = String::new();
    for t in clex::lex(&String::from_utf8_lossy(&b), clex::Options::default()) {
        match t.kind {
            Kind::Comment => {}
            Kind::String => sb.push_str(&gojson::marshal(&Value::str(&t.text))),
            _ => sb.push_str(&t.text),
        }
        sb.push(' ');
    }
    let clean = RE_TRAILING_COMMA.replace_all(&sb, "$1");
    match parse_tsconfig(&clean) {
        Some((base_url, paths)) => Some(Tsconfig { base_url, paths, dir: path_dir(rel) }),
        None => {
            e.unread_add(rel, "tsconfig.json を読めない（パスの別名を解決できない）");
            None
        }
    }
}

/// Go の encoding/json と同じく、キーは大文字と小文字を区別せずに探す（同じ綴りを優先し、後に書いたものを使う）。
fn field<'a>(kv: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    kv.iter().rev().find(|(k, _)| k == key).or_else(|| kv.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case(key))).map(|(_, v)| v)
}

/// compilerOptions の baseUrl と paths を読む。形が違えば None（Go の json.Unmarshal の失敗に当たる）。
fn parse_tsconfig(s: &str) -> Option<(String, BTreeMap<String, Vec<String>>)> {
    let v = gojson::parse(s).ok()?;
    let mut base_url = String::new();
    let mut paths = BTreeMap::new();
    let top = match &v {
        Value::Obj(kv) => kv,
        Value::Null => return Some((base_url, paths)),
        _ => return None,
    };
    let co = match field(top, "compilerOptions") {
        None | Some(Value::Null) => return Some((base_url, paths)),
        Some(Value::Obj(kv)) => kv,
        Some(_) => return None,
    };
    match field(co, "baseUrl") {
        None | Some(Value::Null) => {}
        Some(Value::Str(s)) => base_url = s.clone(),
        Some(_) => return None,
    }
    match field(co, "paths") {
        None | Some(Value::Null) => {}
        Some(Value::Obj(kv)) => {
            for (k, x) in kv {
                let list = match x {
                    Value::Null => vec![],
                    Value::Arr(a) => {
                        let mut out = vec![];
                        for y in a {
                            match y {
                                Value::Str(s) => out.push(s.clone()),
                                Value::Null => out.push(String::new()),
                                _ => return None,
                            }
                        }
                        out
                    }
                    _ => return None,
                };
                paths.insert(k.clone(), list);
            }
        }
        Some(_) => return None,
    }
    Some((base_url, paths))
}

struct Resolver {
    exists: HashSet<String>,
    cfg: Option<Tsconfig>,
}

impl Resolver {
    /// import の指定をリポジトリの中のファイルにする。
    /// 外のパッケージ（node_modules）は "" を返す（依存として数えない）。解決できない別名は理由を返す。
    fn resolve(&self, from: &str, s: &str) -> (String, String) {
        if s.starts_with("./") || s.starts_with("../") || s == "." || s == ".." {
            let f = self.file(&path_join(&[&path_dir(from), s]));
            if !f.is_empty() {
                return (f, String::new());
            }
            return (String::new(), "読み込む先のファイルが検査範囲に無い".into());
        }
        if let Some(cfg) = &self.cfg {
            for (pat, targets) in &cfg.paths {
                let Some(rest) = match_alias(pat, s) else { continue };
                for t in targets {
                    let p = path_join(&[&cfg.dir, &cfg.base_url, &t.replacen('*', rest, 1)]);
                    let f = self.file(&p);
                    if !f.is_empty() {
                        return (f, String::new());
                    }
                }
                return (String::new(), format!("tsconfig.json のパスの別名 {pat} で解決できない"));
            }
            if !cfg.base_url.is_empty() {
                let f = self.file(&path_join(&[&cfg.dir, &cfg.base_url, s]));
                if !f.is_empty() {
                    return (f, String::new());
                }
            }
        }
        (String::new(), String::new()) // 外のパッケージ
    }

    fn file(&self, p: &str) -> String {
        let p = path_clean(p);
        let mut cands = vec![p.clone()];
        for x in EXTS {
            cands.push(format!("{p}{x}"));
        }
        cands.push(format!("{p}.d.ts"));
        for x in EXTS {
            cands.push(format!("{p}/index{x}"));
        }
        // .js と書いて .ts を指す書き方（ESM）にも対応する
        if let Some(b) = p.strip_suffix(".js") {
            cands.push(format!("{b}.ts"));
            cands.push(format!("{b}.tsx"));
        }
        cands.into_iter().find(|c| self.exists.contains(c)).unwrap_or_default()
    }
}

fn match_alias<'a>(pat: &str, s: &'a str) -> Option<&'a str> {
    if let Some(i) = pat.find('*') {
        let (pre, suf) = (&pat[..i], &pat[i + 1..]);
        if s.starts_with(pre) && s.ends_with(suf) && s.len() >= pre.len() + suf.len() {
            return Some(&s[pre.len()..s.len() - suf.len()]);
        }
        return None;
    }
    if pat == s { Some("") } else { None }
}

fn is_test_file(f: &str) -> bool {
    let b = base(f);
    EXTS.iter().any(|x| b.ends_with(&format!(".test{x}")) || b.ends_with(&format!(".spec{x}"))) || format!("/{f}").contains("/__tests__/")
}

/// toks[i] の ( に対応する ) の次の位置。
fn after_parens(toks: &[Token], i: usize) -> usize {
    let mut depth = 0i32;
    for (j, t) in toks.iter().enumerate().skip(i).filter(|(_, t)| t.kind == Kind::Punct) {
        match t.text.as_str() {
            "(" => depth += 1,
            ")" => {
                depth -= 1;
                if depth == 0 {
                    return j + 1;
                }
            }
            _ => {}
        }
    }
    toks.len()
}

/// toks[i] から始まる describe・it・test の呼び出しの、名前の前の ( の位置と、describe か。
/// it.only・test.concurrent・test.describe（Playwright）と、引数を取る it.each([…])・it.each`…`・it.skipIf(…) も読む。
fn test_call(toks: &[Token], i: usize) -> Option<(usize, bool)> {
    let word = |k: usize| toks.get(k).filter(|t| t.kind == Kind::Ident).map(|t| t.text.as_str());
    let is = |k: usize, p: &str| toks.get(k).is_some_and(|t| t.kind == Kind::Punct && t.text == p);
    let head = word(i).filter(|w| matches!(*w, "describe" | "it" | "test"))?;
    // ほかのものの .test(…)（正規表現の /x/.test("abc") など）は、テストではない。Deno.test・QUnit.test・t.test は読む
    if i > 0 && is(i - 1, ".") && !(i > 1 && matches!(word(i - 2), Some("Deno" | "QUnit" | "t"))) {
        return None;
    }
    let mut describe = head == "describe";
    let mut j = i + 1;
    while is(j, ".") {
        let m = word(j + 1)?;
        describe |= m == "describe";
        j += 2;
        if matches!(m, "each" | "for" | "skipIf" | "runIf") {
            j = if is(j, "(") { after_parens(toks, j) } else { j + 1 };
        }
    }
    (is(j, "(") && toks.get(j + 1).is_some_and(|t| matches!(t.kind, Kind::String | Kind::Template))).then_some((j, describe))
}

/// describe・it・test の呼び出しと、受入基準の ID を読む。
/// ID は、呼び出しの最初の文字列（テストの名前）と、直前のコメントから集める。describe の名前に書いた ID は、中のテストすべてに付く。
fn tests(e: &mut Emitter, f: &str, digest: &str, toks: &[Token]) {
    let mut comments: Vec<String> = vec![];
    let mut stack: Vec<(Vec<String>, usize)> = vec![]; // describe の ID と、その呼び出しの ( の位置
    let mut parens: Vec<usize> = vec![]; // 開いている ( の位置
    let mut last_line = 0; // 直前の（コメントでない）語の行
    for (i, t) in toks.iter().enumerate() {
        if t.kind == Kind::Comment {
            // 行末のコメントは、その行のもの（次のテストのものではない）
            if t.line != last_line {
                comments.push(t.text.clone());
            }
            continue;
        }
        last_line = t.line;
        if t.kind == Kind::Punct && t.text == "(" {
            parens.push(i);
        } else if t.kind == Kind::Punct && t.text == ")" {
            let open = parens.pop();
            if stack.last().is_some_and(|s| Some(s.1) == open) {
                stack.pop();
            }
        } else if let Some((open, describe)) = test_call(toks, i) {
            let name = &toks[open + 1].text;
            let mut texts: Vec<&str> = vec![name];
            texts.extend(comments.iter().map(|s| s.as_str()));
            let mut ids = ac_ids("", &texts);
            if describe {
                stack.push((ids, open));
            } else {
                for s in &stack {
                    ids.extend(s.0.iter().cloned());
                }
                let mut seen = HashSet::new();
                for id in ids {
                    if seen.insert(id.clone()) {
                        let ev = e.ev(f, t.line, digest);
                        e.test(&id, name, f, ev);
                    }
                }
            }
        }
        comments.clear();
    }
}

static RE_VUE_SCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<script\b[^>]*>(.*?)</script>").unwrap());

/// Vue の単一ファイル部品（.vue）から <script> の中だけを残し、ほかを空白にする（行の番号は変えない）。
/// <template> と <style> は TypeScript ではないので読まない。<script setup lang="ts"> と <script lang="ts"> の両方を読む。
fn vue_script(src: &str) -> String {
    let mut out = src.as_bytes().to_vec();
    let mut keep = vec![false; src.len()];
    for c in RE_VUE_SCRIPT.captures_iter(src) {
        let m = c.get(1).unwrap();
        for k in &mut keep[m.start()..m.end()] {
            *k = true;
        }
    }
    for (i, b) in out.iter_mut().enumerate() {
        if !keep[i] && *b != b'\n' {
            *b = b' ';
        }
    }
    // 残す範囲は文字の境目で切れているので、UTF-8 として壊れない
    String::from_utf8(out).unwrap_or_default()
}

/// Go の path.Clean（/ 区切り）。
pub(crate) fn path_clean(p: &str) -> String {
    if p.is_empty() {
        return ".".into();
    }
    let rooted = p.starts_with('/');
    let mut out: Vec<&str> = vec![];
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if out.last().is_some_and(|s| *s != "..") {
                    out.pop();
                } else if !rooted {
                    out.push("..");
                }
            }
            s => out.push(s),
        }
    }
    let s = out.join("/");
    match (rooted, s.is_empty()) {
        (true, _) => format!("/{s}"),
        (false, true) => ".".into(),
        (false, false) => s,
    }
}

/// Go の path.Join（空の要素を除いてつなぎ、整える）。
pub(crate) fn path_join(parts: &[&str]) -> String {
    let xs: Vec<&str> = parts.iter().copied().filter(|s| !s.is_empty()).collect();
    if xs.is_empty() {
        return String::new();
    }
    path_clean(&xs.join("/"))
}

/// Go の path.Dir（整えた結果を返す）。
pub(crate) fn path_dir(p: &str) -> String {
    let d = match p.rfind('/') {
        Some(i) => &p[..i + 1],
        None => "",
    };
    path_clean(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telescope::testutil as tt;

    fn reader(tsconfig: &str) -> spec::Reader {
        spec::Reader { lang: "typescript".into(), by: "telescope".into(), tsconfig: tsconfig.into(), ..Default::default() }
    }

    // TypeScript の読み取り：ファイルを部品にし、型の宣言（class・interface・type）・import の依存（相対・tsconfig の別名）・
    // テストと受入基準の結び付き（describe・it・test の題とコメント）・変数で読み込む先を決める import の未観測を出す。
    // テストの名前の書き方と、ID の付く範囲
    #[test]
    fn test_call_forms() {
        let src = r#"describe("AC-0001-01 opt", { timeout: 5 }, () => {
  it("in1", () => { expect(/^a/.test("abc")).toBe(true); });
  it("in2", () => { render(<p>Don't</p>); });
});
it("outside", () => {}); // AC-0001-09
it("next", () => {});
it.each([[1, (2)]])("AC-0001-02の確認 %i", () => {});
// AC-0001-03
test.each`a|b`("table", () => {});
it.only("テストAC-0001-04", () => {});
test.describe("AC-0001-05", () => { test("pw", () => {}); });
"#;
        let root = tt::write(&[("src/a.test.tsx", src)]);
        let sc = tt::scope(root.path(), &["src/**"], &[]);
        let rd = spec::Reader { lang: "typescript".into(), by: "telescope".into(), ..Default::default() };
        let (facts, _) = observe(&sc, &rd, "0.1.0");
        let mut got: Vec<String> = facts.iter().filter(|f| f.predicate == "tested_by").map(|f| format!("{} {}", f.subject, f.str_value("test"))).collect();
        got.sort();
        assert_eq!(got, ["AC-0001-01 in1", "AC-0001-01 in2", "AC-0001-02 AC-0001-02の確認 %i", "AC-0001-03 table", "AC-0001-04 テストAC-0001-04", "AC-0001-05 pw"]);
    }

    #[test]
    fn observe_typescript() {
        let root = tt::write(&[
            (
                "tsconfig.json",
                r#"{
  // コメントも書ける
  "compilerOptions": { "baseUrl": ".", "paths": { "@infra/*": ["src/payment/infrastructure/*"] } }
}"#,
            ),
            (
                "src/payment/domain/payment.ts",
                r#"import { Gateway } from "@infra/gateway";
import type { Money } from "./money";
import * as fs from "fs";
const s = "import { X } from '../infrastructure/x'";
export class Payment {}
export interface Approval {}
export type Amount = number;
export async function load(name: string) { return import(name); }
"#,
            ),
            ("src/payment/domain/money.ts", "export class Money {}\n"),
            ("src/payment/infrastructure/gateway.ts", "const m = require('./' + 'x');\nexport class Gateway {}\n"),
            (
                "src/payment/domain/payment.test.ts",
                r#"import { Payment } from "./payment";

describe("AC-0001-01 承認", () => {
  it("approves total", () => {});
  test("AC-0001-02 rounds", () => {});
});

// AC-0001-03
it("plain", () => {});
const helper = () => "AC-0009-09";
"#,
            ),
        ]);
        let sc = tt::scope(root.path(), &["src/**"], &["src/payment/domain/**=payment/domain", "src/payment/infrastructure/**=payment/infrastructure"]);
        let (facts, unread) = observe(&sc, &reader("tsconfig.json"), "0.1.0");
        let lines = tt::lines(&facts);
        tt::has(&lines, &["is_unit", "src/payment/domain/payment.ts", "layer=domain"]);
        tt::has(&lines, &["declares_type", "src/payment/domain/payment.ts.Payment"]);
        tt::has(&lines, &["declares_type", "src/payment/domain/payment.ts.Approval"]);
        tt::has(&lines, &["declares_type", "src/payment/domain/payment.ts.Amount"]);
        tt::has(&lines, &["depends_on", "src/payment/domain/payment.ts", "target=src/payment/infrastructure/gateway.ts", "to_layer=infrastructure"]); // tsconfig の別名
        tt::has(&lines, &["depends_on", "src/payment/domain/payment.ts", "target=src/payment/domain/money.ts"]); // import type も依存
        tt::none(&lines, &["depends_on", "target=src/payment/infrastructure/x.ts"]); // 文字列の中の import は読まない
        // describe の題の ID は、中の it・test すべてに付く
        tt::has(&lines, &["tested_by", "AC-0001-01", "test=approves", "total"]);
        tt::has(&lines, &["tested_by", "AC-0001-02", "test=AC-0001-02", "rounds"]);
        tt::has(&lines, &["tested_by", "AC-0001-03", "test=plain"]);
        tt::none(&lines, &["tested_by", "AC-0009-09"]);
        let un = tt::unread(&unread).join("\n");
        for want in ["payment.ts:8 の import(…)：読み込む先が変数", "gateway.ts:1 の require：読み込む先が変数"] {
            assert!(un.contains(want), "{want} がありません:\n{un}");
        }
    }

    // Vue の単一ファイル部品（.vue）：<script> の中だけを TypeScript として読む。<template> の中の import のような文字は読まない。
    #[test]
    fn observe_vue() {
        let root = tt::write(&[
            ("frontend/tsconfig.app.json", r#"{ "compilerOptions": { "baseUrl": ".", "paths": { "@/*": ["src/*"] } } }"#),
            (
                "frontend/src/components/BookList.vue",
                r#"<template>
  <div>import { X } from "../infra/x"</div>
</template>

<script setup lang="ts">
import { listBooks } from "@/api/books";
import BookRow from "./BookRow.vue";
interface Props { year: number }
</script>

<style scoped>
.a { color: red; }
</style>
"#,
            ),
            ("frontend/src/components/BookRow.vue", "<script lang=\"ts\">\nexport default {}\n</script>\n"),
            ("frontend/src/api/books.ts", "export async function listBooks() { return []; }\n"),
            (
                "frontend/src/components/BookList.test.ts",
                r#"import { mount } from "@vue/test-utils";
import BookList from "./BookList.vue";
// AC-0001-01
it("lists books", () => {});
"#,
            ),
        ]);
        let sc = tt::scope(root.path(), &["frontend/src/**"], &["frontend/src/components/**=reading/ui", "frontend/src/api/**=reading/infrastructure"]);
        let (facts, unread) = observe(&sc, &reader("frontend/tsconfig.app.json"), "0.1.0");
        let lines = tt::lines(&facts);
        tt::has(&lines, &["is_unit", "frontend/src/components/BookList.vue", "layer=ui"]);
        tt::has(&lines, &["depends_on", "frontend/src/components/BookList.vue", "target=frontend/src/api/books.ts", "to_layer=infrastructure"]);
        tt::has(&lines, &["depends_on", "frontend/src/components/BookList.vue", "target=frontend/src/components/BookRow.vue"]);
        tt::has(&lines, &["declares_type", "frontend/src/components/BookList.vue.Props"]);
        tt::none(&lines, &["depends_on", "target=frontend/src/infra/x.ts"]);
        tt::has(&lines, &["tested_by", "AC-0001-01", "test=lists", "books"]);
        for u in tt::unread(&unread) {
            assert!(!u.contains("BookList.vue"), "BookList.vue に未観測があります：{u}");
        }
    }

    // 壊れた tsconfig.json は未観測になる（別名を解決できない）。
    #[test]
    fn broken_tsconfig() {
        let root = tt::write(&[("tsconfig.json", "{ \"compilerOptions\": [1] }"), ("src/a.ts", "export class A {}\n")]);
        let sc = tt::scope(root.path(), &["src/**"], &["src/**=a/domain"]);
        let (_, unread) = observe(&sc, &reader(""), "0.1.0");
        assert_eq!(tt::unread(&unread), vec!["tsconfig.json：tsconfig.json を読めない（パスの別名を解決できない）"]);
    }

    #[test]
    fn paths_like_go() {
        assert_eq!(path_join(&["", "src/a"]), "src/a");
        assert_eq!(path_join(&["src/a", "../b"]), "src/b");
        assert_eq!(path_join(&[".", ".", "x"]), "x");
        assert_eq!(path_dir("a.ts"), ".");
        assert_eq!(path_dir("src/a.ts"), "src");
        assert_eq!(path_clean("../../a"), "../../a");
    }
}

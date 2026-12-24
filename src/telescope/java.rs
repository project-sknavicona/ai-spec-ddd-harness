//! Java のコード解析。字句解析で、法則に要る観測事実だけを読む。
//! 部品はパッケージのフォルダー。import と、継承・実装（extends・implements）を依存として読む。

use std::collections::{BTreeSet, HashMap};

use super::clex::{self, Kind, Token};
use super::{Emitter, Place, Scope, Unread, ac_ids};
use crate::fact::Fact;
use crate::spec;
use crate::util::{base, dir};

struct Parsed {
    file: String,
    digest: String,
    pkg: String,
    place: Option<Place>,
    toks: Vec<Token>,
    /// ソース（型の項目を読むため）
    src: String,
    imports: Vec<Imp>,
    types: Vec<String>,
    /// extends・implements に完全な名前（a.b.C）で書かれた型
    supers: Vec<Imp>,
}

struct Imp {
    /// a.b.C か a.b（* のとき）
    name: String,
    wildcard: bool,
    line: usize,
}

/// 検査範囲の Java のファイルを読む。
pub fn observe(sc: &Scope, rd: &spec::Reader, tool_version: &str) -> (Vec<Fact>, Vec<Unread>) {
    let mut e = Emitter::new(sc, "java", tool_version);
    let mut files: Vec<Parsed> = vec![];
    let mut by_fqcn: HashMap<String, String> = HashMap::new(); // a.b.C → パッケージのフォルダー
    let mut pkg_dir: HashMap<String, String> = HashMap::new(); // a.b → パッケージのフォルダー
    for f in e.files(&[".java"]) {
        let Some((src, digest)) = e.read(&f, &rd.encoding) else { continue };
        let mut p = Parsed {
            file: f.clone(),
            digest,
            pkg: String::new(),
            place: sc.place_of(&f),
            toks: clex::lex(&src, clex::Options { text_blocks: true, ..Default::default() }),
            src: src.clone(),
            imports: vec![],
            types: vec![],
            supers: vec![],
        };
        scan(&mut p);
        let d = dir(&f);
        if !p.pkg.is_empty() {
            pkg_dir.entry(p.pkg.clone()).or_insert_with(|| d.clone());
            for t in &p.types {
                by_fqcn.insert(format!("{}.{t}", p.pkg), d.clone());
            }
            let b = base(&f);
            by_fqcn.insert(format!("{}.{}", p.pkg, b.strip_suffix(".java").unwrap_or(b)), d.clone());
        }
        files.push(p);
    }
    for p in &files {
        let is_test = is_test_file(&p.file);
        let Some(place) = &p.place else {
            if is_test {
                tests(&mut e, p);
            } else {
                e.mapped(&p.file);
            }
            continue;
        };
        let d = dir(&p.file);
        let ev = e.ev(&p.file, 1, &p.digest);
        if !e.unit(&d, place, &p.pkg, ev) {
            continue;
        }
        if is_test {
            tests(&mut e, p);
            continue;
        }
        for t in &p.types {
            let ev = e.ev(&p.file, type_line(p, t), &p.digest);
            e.type_decl(&d, t, place, ev);
            e.type_fields(&d, t, &p.src, type_line(p, t), &p.file, &p.digest);
        }
        for im in &p.imports {
            let target = if im.wildcard { pkg_dir.get(&im.name) } else { by_fqcn.get(&im.name) };
            if let Some(target) = target.filter(|t| !t.is_empty()) {
                let ev = e.ev(&p.file, im.line, &p.digest);
                e.rel(&d, target, ev, vec![]);
            }
        }
        // 継承・実装：単純な名前で書いた型は、同じパッケージか import した型なので、上で依存になっている。
        // 完全な名前（a.b.C）で書いた型だけを、ここで依存にする。
        for sp in &p.supers {
            if let Some(target) = by_fqcn.get(&sp.name).filter(|t| !t.is_empty()) {
                let ev = e.ev(&p.file, sp.line, &p.digest);
                e.rel(&d, target, ev, vec![]);
            }
        }
        dynamic(&mut e, p);
    }
    e.finish()
}

/// package・import・型の宣言を読む。
fn scan(p: &mut Parsed) {
    let code = clex::code(&p.toks);
    let mut i = 0;
    while i < code.len() {
        let t = &code[i];
        if t.kind != Kind::Ident {
            i += 1;
            continue;
        }
        match t.text.as_str() {
            "package" => {
                if i == 0 || code[i - 1].text != "." {
                    let (name, j) = qualified(&code, i + 1);
                    if !name.is_empty() && p.pkg.is_empty() {
                        p.pkg = name;
                    }
                    i = j; // Go と同じく、続けて 1 つ進む
                }
            }
            "import" => {
                if i > 0 && code[i - 1].text == "." {
                    i += 1;
                    continue;
                }
                let mut j = i + 1;
                let is_static = j < code.len() && code[j].text == "static";
                if is_static {
                    j += 1;
                }
                let (mut name, mut k) = qualified(&code, j);
                let mut wild = false;
                if k + 1 < code.len() && code[k].text == "." && code[k + 1].text == "*" {
                    wild = true;
                    k += 2;
                }
                if !name.is_empty() {
                    if is_static && !wild && name.contains('.') {
                        name.truncate(name.rfind('.').unwrap()); // static import の最後はメンバーの名前
                    }
                    p.imports.push(Imp { name, wildcard: wild, line: t.line });
                }
                i = k; // Go と同じく、続けて 1 つ進む
            }
            "extends" | "implements" => {
                let mut j = i + 1;
                while j < code.len() {
                    let (name, mut k) = qualified(&code, j);
                    if name.is_empty() {
                        break;
                    }
                    if name.contains('.') {
                        p.supers.push(Imp { name, wildcard: false, line: code[j].line });
                    }
                    if k < code.len() && code[k].text == "<" {
                        // 型引数は飛ばす
                        let mut depth = 0i32;
                        while k < code.len() {
                            if code[k].text == "<" {
                                depth += 1;
                            } else if code[k].text == ">" {
                                depth -= 1;
                                if depth == 0 {
                                    k += 1;
                                    break;
                                }
                            }
                            k += 1;
                        }
                    }
                    if k < code.len() && code[k].text == "," {
                        j = k + 1;
                        continue;
                    }
                    break;
                }
            }
            "class" | "interface" | "enum" | "record" => {
                // Foo.class、@interface の注釈の宣言は読まない
                if !(i > 0 && (code[i - 1].text == "." || code[i - 1].text == "@")) && i + 1 < code.len() && code[i + 1].kind == Kind::Ident {
                    p.types.push(code[i + 1].text.clone());
                }
            }
            _ => {}
        }
        i += 1;
    }
}

/// a.b.C の形の名前を読み、名前と次の位置を返す。
fn qualified(code: &[Token], mut i: usize) -> (String, usize) {
    let mut parts: Vec<&str> = vec![];
    while i < code.len() && code[i].kind == Kind::Ident {
        parts.push(&code[i].text);
        if i + 2 < code.len() && code[i + 1].text == "." && code[i + 2].kind == Kind::Ident {
            i += 2;
            continue;
        }
        i += 1;
        break;
    }
    (parts.join("."), i)
}

fn type_line(p: &Parsed, name: &str) -> usize {
    let code = clex::code(&p.toks);
    for i in 1..code.len() {
        if code[i].text == name && code[i - 1].kind == Kind::Ident && matches!(code[i - 1].text.as_str(), "class" | "interface" | "enum" | "record") {
            return code[i].line;
        }
    }
    1
}

fn is_test_file(f: &str) -> bool {
    let b = base(f);
    f.contains("/src/test/") || f.starts_with("src/test/") || b.ends_with("Test.java") || b.ends_with("Tests.java") || b.ends_with("IT.java")
}

/// @Test などの注釈を持つメソッドと、受入基準の ID を読む。
/// ID は、メソッドの名前、注釈の文字列（@DisplayName など）、直前のコメントから集める。
fn tests(e: &mut Emitter, p: &Parsed) {
    let toks = &p.toks;
    let mut texts: Vec<String> = vec![]; // 前の文の終わりからの、コメントと注釈の文字列
    let mut test_anno = false;
    let mut i = 0;
    while i < toks.len() {
        let t = &toks[i];
        if t.kind == Kind::Comment {
            // 文の終わりと同じ行のコメントは、その行のもの（次のテストのものではない）
            let trailing = toks[..i].iter().rev().find(|p| p.kind != Kind::Comment).is_some_and(|p| p.line == t.line && matches!(p.text.as_str(), ";" | "{" | "}"));
            if !trailing {
                texts.push(t.text.clone());
            }
        } else if t.kind == Kind::Punct && (t.text == ";" || t.text == "{" || t.text == "}") {
            texts.clear();
            test_anno = false;
        } else if t.kind == Kind::Punct && t.text == "@" && i + 1 < toks.len() {
            // パッケージから書いた注釈（@org.junit.jupiter.api.Test）は、最後の語が名前
            while i + 3 < toks.len() && toks[i + 2].text == "." && toks[i + 3].kind == Kind::Ident {
                i += 2;
            }
            let name = &toks[i + 1].text;
            if name.ends_with("Test") {
                test_anno = true;
            }
            // 注釈の引数の文字列を集める
            let mut j = i + 2;
            if j < toks.len() && toks[j].text == "(" {
                let mut depth = 0i32;
                while j < toks.len() {
                    if toks[j].text == "(" {
                        depth += 1;
                    } else if toks[j].text == ")" {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    } else if toks[j].kind == Kind::String {
                        texts.push(toks[j].text.clone());
                    }
                    j += 1;
                }
                i = j;
            } else {
                i += 1;
            }
        } else if test_anno && t.kind == Kind::Ident && i + 1 < toks.len() && toks[i + 1].text == "(" {
            let refs: Vec<&str> = texts.iter().map(|s| s.as_str()).collect();
            for id in ac_ids(&t.text, &refs) {
                let ev = e.ev(&p.file, t.line, &p.digest);
                e.test(&id, &t.text, &p.file, ev);
            }
            texts.clear();
            test_anno = false;
        }
        i += 1;
    }
}

/// リフレクションや DI による結び付きを見つけ、未観測として出す。
fn dynamic(e: &mut Emitter, p: &Parsed) {
    let code = clex::code(&p.toks);
    let mut found: BTreeSet<String> = BTreeSet::new();
    let mut i = 0;
    while i + 2 < code.len() {
        let t = &code[i];
        if t.text == "Class" && code[i + 1].text == "." && code[i + 2].text == "forName" {
            found.insert("Class.forName".into());
        } else if t.text == "@" && matches!(code[i + 1].text.as_str(), "Autowired" | "Inject" | "Resource") {
            found.insert(format!("@{}", code[i + 1].text));
        }
        i += 1;
    }
    if !found.is_empty() {
        let list: Vec<String> = found.into_iter().collect();
        e.unread_add(
            &format!("{} の実行時の結び付き", p.file),
            &format!("リフレクションや DI（{}）で、接続するモジュールがソースから決まらない", list.join("・")),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telescope::testutil as tt;

    fn reader(enc: &str) -> spec::Reader {
        spec::Reader { lang: "java".into(), by: "telescope".into(), encoding: enc.into(), ..Default::default() }
    }

    // Java の読み取り：パッケージのフォルダーを部品にし、型の宣言・import の依存（層をまたぐもの）・テストと受入基準の結び付き・
    // 実行時の結び付き（DI・リフレクション）の未観測を出す。
    #[test]
    fn observe_java() {
        let root = tt::write(&[
            (
                "src/main/java/shop/ordering/domain/Order.java",
                r#"package shop.ordering.domain;

import java.util.List;
import shop.ordering.infra.OrderDao;

/** 注文 */
public class Order {
    private OrderDao dao;
    static class Line {}
}
"#,
            ),
            ("src/main/java/shop/ordering/domain/Money.java", "package shop.ordering.domain;\npublic record Money(long v) {}\n"),
            (
                "src/main/java/shop/ordering/infra/OrderDao.java",
                r#"package shop.ordering.infra;

import shop.ordering.domain.*;
import org.springframework.beans.factory.annotation.Autowired;

public class OrderDao {
    @Autowired Object x;
    void f() throws Exception { Class.forName("shop.X"); }
}
"#,
            ),
            (
                "src/test/java/shop/ordering/domain/OrderTest.java",
                r#"package shop.ordering.domain;

import org.junit.jupiter.api.*;

class OrderTest {
    // AC-0001-01
    @Test
    void places() {}

    @Test
    @DisplayName("AC-0001-02 と AC-0001-03")
    void rounds() {}

    @ParameterizedTest
    void ac_0001_04_param() {}

    void helper() {} // AC-0009-09 はテストではない
}
"#,
            ),
        ]);
        let sc = tt::scope(
            root.path(),
            &["src/**"],
            &[
                "src/main/java/shop/ordering/domain/**=ordering/domain",
                "src/main/java/shop/ordering/infra/**=ordering/infrastructure",
                "src/test/java/**=ordering/test",
            ],
        );
        let (facts, unread) = observe(&sc, &reader(""), "0.1.0");
        let lines = tt::lines(&facts);
        tt::has(&lines, &["is_unit", "src/main/java/shop/ordering/domain", "name=shop.ordering.domain", "layer=domain"]);
        tt::has(&lines, &["declares_type", "src/main/java/shop/ordering/domain.Order", "name=Order"]);
        tt::has(&lines, &["declares_type", "src/main/java/shop/ordering/domain.Money", "name=Money"]); // record も型
        // domain → infrastructure の依存（LAYER-DIRECTION の材料）。java.util の import は依存にしない
        tt::has(&lines, &["depends_on", "src/main/java/shop/ordering/domain", "target=src/main/java/shop/ordering/infra", "to_layer=infrastructure"]);
        tt::none(&lines, &["depends_on", "target=java/util"]);
        // テスト：コメント・@DisplayName・小文字のメソッド名から ID を読む。@Test の無いメソッドは読まない
        tt::has(&lines, &["tested_by", "AC-0001-01", "test=places"]);
        tt::has(&lines, &["tested_by", "AC-0001-02", "test=rounds"]);
        tt::has(&lines, &["tested_by", "AC-0001-03", "test=rounds"]);
        tt::has(&lines, &["tested_by", "AC-0001-04", "test=ac_0001_04_param"]);
        tt::none(&lines, &["tested_by", "AC-0009-09"]);
        let un = tt::unread(&unread).join("\n");
        assert!(un.contains("OrderDao.java の実行時の結び付き") && un.contains("@Autowired"), "DI・リフレクションの未観測がありません:\n{un}");
    }

    // 文字コード：Shift_JIS の指定があれば、日本語の名前のクラスも読める。
    #[test]
    fn observe_shift_jis() {
        let mut src = b"package a.domain;\npublic class ".to_vec();
        src.extend_from_slice(&[0x92, 0x8d, 0x95, 0xb6]); // 注文（Shift_JIS）
        src.extend_from_slice(b" {}\n");
        let root = tt::write_bytes(&[("src/a/domain/X.java", &src)]);
        let sc = tt::scope(root.path(), &["src/**"], &["src/a/domain/**=a/domain"]);
        let (facts, unread) = observe(&sc, &reader("shift_jis"), "0.1.0");
        tt::has(&tt::lines(&facts), &["declares_type", "name=注文"]);
        assert!(unread.is_empty(), "未観測があります：{:?}", tt::unread(&unread));
        // 指定が無ければ、UTF-8 として読めないので未観測になる
        let (_, unread) = observe(&sc, &reader(""), "0.1.0");
        assert_eq!(tt::unread(&unread), vec!["src/a/domain/X.java：文字コードを読めない（UTF-8 として読めない）"]);
    }
}

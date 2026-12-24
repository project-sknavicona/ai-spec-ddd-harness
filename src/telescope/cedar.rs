//! Cedar のスキーマ（`.cedarschema`。人が読む形式）のコード解析。字句解析で、宣言の名前だけを読む。
//! 部品はファイル。エンティティ型（entity）と共通型（type）の宣言を、型の宣言として読む。
//! スキーマには import が無いので、依存は読まない。操作（action）は型ではないので読まない。
//! JSON 形式のスキーマ（`.cedarschema.json`）と、ポリシー（`.cedar`）は読まない。

use super::{Emitter, Scope, Unread};
use crate::fact::Fact;
use crate::spec;
use crate::util::base;

/// このファイルが読む拡張子。
const EXT: &str = ".cedarschema";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum K {
    Ident,
    Str,
    Punct,
}

#[derive(Debug, Clone)]
struct Tok {
    kind: K,
    text: String,
    line: usize,
}

/// Cedar のスキーマの字句解析を行う。コメント（// から行末）は捨て、文字列（"…"。\ でエスケープ）は 1 つの語にする。
fn lex(src: &str) -> Vec<Tok> {
    let s = src.as_bytes();
    let mut out = vec![];
    let (mut i, mut line) = (0usize, 1usize);
    while i < s.len() {
        let c = s[i];
        if c == b'\n' {
            line += 1;
            i += 1;
        } else if c.is_ascii_whitespace() {
            i += 1;
        } else if c == b'/' && s.get(i + 1) == Some(&b'/') {
            while i < s.len() && s[i] != b'\n' {
                i += 1;
            }
        } else if c == b'"' {
            let (l0, start) = (line, i + 1);
            i += 1;
            while i < s.len() && s[i] != b'"' {
                if s[i] == b'\\' {
                    i += 1;
                }
                if s.get(i) == Some(&b'\n') {
                    line += 1;
                }
                i += 1;
            }
            let end = i.min(s.len());
            out.push(Tok { kind: K::Str, text: String::from_utf8_lossy(&s[start..end]).into_owned(), line: l0 });
            i += 1;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == b'_') {
                i += 1;
            }
            out.push(Tok { kind: K::Ident, text: String::from_utf8_lossy(&s[start..i]).into_owned(), line });
        } else {
            // 記号は 1 文字ずつ（ASCII でない文字は、文字の途中で切らないよう 1 文字分進める）
            let n = src[i..].chars().next().map_or(1, char::len_utf8);
            out.push(Tok { kind: K::Punct, text: src[i..i + n].to_string(), line });
            i += n;
        }
    }
    out
}

fn is(t: Option<&Tok>, kind: K, text: &str) -> bool {
    t.is_some_and(|t| t.kind == kind && t.text == text)
}

/// 宣言の終わり（かっこの外の ;）の次の位置を返す。; が無いまま名前空間が閉じたら、その } の位置を返す。
fn skip_decl(toks: &[Tok], mut i: usize) -> usize {
    let mut depth = 0usize;
    while i < toks.len() {
        let t = &toks[i];
        if t.kind == K::Punct {
            match t.text.as_str() {
                "{" | "[" | "(" => depth += 1,
                "}" | "]" | ")" if depth == 0 => return i,
                "}" | "]" | ")" => depth -= 1,
                ";" if depth == 0 => return i + 1,
                _ => {}
            }
        }
        i += 1;
    }
    i
}

/// スキーマの宣言から、エンティティ型と共通型の名前と行を返す。
/// 宣言の先頭の語だけを見るので、属性の名前が entity・type でも（例：`{ type: String }`）宣言と取り違えない。
fn declared_types(toks: &[Tok]) -> Vec<(String, usize)> {
    let mut out = vec![];
    let mut i = 0;
    while i < toks.len() {
        let t = &toks[i];
        // 注釈（@doc("…") など）は飛ばす
        if t.kind == K::Punct && t.text == "@" {
            i += 2;
            if is(toks.get(i), K::Punct, "(") {
                i = skip_decl(toks, i + 1) + 1;
            }
            continue;
        }
        if t.kind != K::Ident {
            i += 1; // 名前空間を閉じる } など
            continue;
        }
        match t.text.as_str() {
            "namespace" => {
                // namespace A::B { … }：{ の中の宣言を続けて読む
                while i < toks.len() && !is(toks.get(i), K::Punct, "{") {
                    i += 1;
                }
                i += 1;
            }
            "entity" => {
                // entity A, B in [C] { … };：名前は , で並べられる
                let mut j = i + 1;
                while let Some(n) = toks.get(j).filter(|n| n.kind == K::Ident) {
                    out.push((n.text.clone(), n.line));
                    if !is(toks.get(j + 1), K::Punct, ",") {
                        break;
                    }
                    j += 2;
                }
                i = skip_decl(toks, i + 1);
            }
            "type" => {
                if let Some(n) = toks.get(i + 1).filter(|n| n.kind == K::Ident)
                    && is(toks.get(i + 2), K::Punct, "=")
                {
                    out.push((n.text.clone(), n.line));
                }
                i = skip_decl(toks, i + 1);
            }
            _ => i = skip_decl(toks, i + 1), // action など
        }
    }
    out
}

/// Cedar のスキーマを読む。
pub fn observe(sc: &Scope, rd: &spec::Reader, tool_version: &str) -> (Vec<Fact>, Vec<Unread>) {
    let mut e = Emitter::new(sc, "cedar", tool_version);
    for f in e.files(&[EXT]) {
        let Some((src, digest)) = e.read(&f, &rd.encoding) else { continue };
        let Some(place) = e.mapped(&f) else { continue };
        let b = base(&f);
        let ev = e.ev(&f, 1, &digest);
        if !e.unit(&f, &place, b.strip_suffix(EXT).unwrap_or(b), ev) {
            continue;
        }
        for (name, line) in declared_types(&lex(&src)) {
            let ev = e.ev(&f, line, &digest);
            e.type_decl(&f, &name, &place, ev);
        }
    }
    e.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telescope::testutil as tt;

    fn probe(files: &[(&str, &str)], places: &[&str]) -> (Vec<String>, String) {
        let root = tt::write(files);
        let sc = tt::scope(root.path(), &["src/**"], places);
        let rd = spec::Reader { lang: "cedar".into(), by: "telescope".into(), ..Default::default() };
        let (facts, unread) = observe(&sc, &rd, "0.1.0");
        (tt::lines(&facts), tt::unread(&unread).join("\n"))
    }

    const SCHEMA: &str = r#"// entity Commented;  コメントの中の宣言は読まない
namespace Authz::Core {
  @doc("利用者。entity Fake; と書いてあっても文字列の中")
  entity User in [Group] {
    name: String,
    type: String,      // 属性の名前が type でも、宣言ではない
    entity: Long,
  } tags String;
  entity Group, Team;
  entity Status enum ["active", "retired"];
  type Money = { amount: Long, currency: String };
  action "閲覧する", edit appliesTo {
    principal: [User],
    resource: [Document],
    context: { ip: ipaddr },
  };
}
entity Document in [Folder];
"#;

    // Cedar のスキーマの読み取り：ファイルを部品にし、エンティティ型（, で並べたもの・enum を含む）と共通型の宣言を読む。
    // コメント・文字列・注釈の中、属性の名前、操作（action）は、型の宣言として読まない。
    #[test]
    fn observe_cedar_schema() {
        let (lines, un) = probe(&[("src/authorization/schema/authz.cedarschema", SCHEMA)], &["src/authorization/schema/**=authorization/domain"]);
        let unit = "src/authorization/schema/authz.cedarschema";
        tt::has(&lines, &["is_unit", unit, "context=authorization", "layer=domain", "lang=cedar", "name=authz"]);
        for name in ["User", "Group", "Team", "Status", "Money", "Document"] {
            tt::has(&lines, &["declares_type", &format!("{unit}.{name}"), &format!("name={name}"), "context=authorization"]);
        }
        for name in ["Commented", "Fake", "String", "Folder", "edit", "type", "entity", "Core"] {
            tt::none(&lines, &["declares_type", &format!("name={name}")]);
        }
        assert_eq!(lines.iter().filter(|l| l.starts_with("declares_type")).count(), 6, "{lines:?}");
        assert!(un.is_empty(), "{un}");
    }

    // 行の番号は、宣言の名前のある行。コンテキストへの対応が無いファイルは、未観測になる。
    #[test]
    fn lines_and_unmapped() {
        let toks = lex(SCHEMA);
        let ds = declared_types(&toks);
        assert_eq!(ds.iter().find(|(n, _)| n == "User").unwrap().1, 4);
        assert_eq!(ds.iter().find(|(n, _)| n == "Document").unwrap().1, 18);
        let (lines, un) = probe(&[("src/other/x.cedarschema", "entity A;")], &["src/authorization/**=authorization/domain"]);
        assert!(lines.is_empty(), "{lines:?}");
        assert!(un.contains("src/other"), "{un}");
    }

    // 閉じていない宣言や文字列でも、止まらずに読み終える。
    #[test]
    fn broken_input_does_not_hang() {
        for src in ["entity", "entity A {", "namespace X {", "type T =", "\"abc", "@doc(", "entity A, ", "} } ;", "action \"x\" appliesTo {"] {
            let _ = declared_types(&lex(src));
        }
        assert_eq!(declared_types(&lex("entity A { x: { y: Long } }; entity B;")).len(), 2);
    }
}

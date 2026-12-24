//! 型の項目（フィールド・プロパティ）を読む。外部のシステムとの約束の項目を、翻訳する層（腐敗防止層）の型と照合するため
//! （EXTERNAL-ACL-FIELDS）。
//!
//! 読むのは、型の本体に直接書いた項目だけ。継承・埋め込み・別の型から合成した項目は読まない。
//! 項目の名前に加え、送受信のときの名前（wire）を、次の書き方から読む：
//!   - Go：タグの json:"名前"（"-" の項目は送受信しないので読まない）
//!   - Java：@JsonProperty("名前")・@SerializedName("名前")
//!   - Rust：#[serde(rename = "名前")]
//!   - Python：Field(alias="名前")
//!   - TypeScript：書き方が無いので読まない（プロパティの名前がそのまま送受信の名前になる）

use super::clex::{self, Kind, Token};

/// 型の項目の 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDecl {
    pub name: String,
    /// 送受信のときの名前。書いていなければ空
    pub wire: String,
    pub line: usize,
}

/// 型の項目を読む。項目を持つ形の型（構造体・クラス・インターフェース・レコードなど）でなければ None。
/// lang はコード解析の言語（go・java・typescript・python・rust）。line は型の名前がある行。
pub fn read(lang: &str, src: &str, name: &str, line: usize) -> Option<Vec<FieldDecl>> {
    match lang {
        "python" => python(src, line),
        "go" => {
            let code = clex::code(&clex::lex(src, clex::Options { raw_strings: true, ..Default::default() }));
            let i = find_name(&code, name, line)?;
            // type 名前 [型引数] struct {
            let mut j = i + 1;
            if at(&code, j) == "[" {
                j = skip_group(&code, j)?;
            }
            if at(&code, j) != "struct" || at(&code, j + 1) != "{" {
                return None;
            }
            Some(go(&code, j + 1))
        }
        "java" => {
            let code = clex::code(&clex::lex(src, clex::Options { text_blocks: true, ..Default::default() }));
            let i = find_name(&code, name, line)?;
            if i > 0 && at(&code, i - 1) == "record" {
                let mut j = i + 1;
                if at(&code, j) == "<" {
                    j = skip_angle(&code, j)?;
                }
                if at(&code, j) != "(" {
                    return None;
                }
                return Some(java_record(&code, j));
            }
            if i == 0 || !matches!(at(&code, i - 1), "class" | "interface") {
                return None;
            }
            let open = body_open(&code, i + 1)?;
            Some(java_class(&code, open))
        }
        "typescript" => {
            let code = clex::code(&clex::lex(src, clex::Options { templates: true, regex: true, ..Default::default() }));
            let i = find_name(&code, name, line)?;
            let open = if i > 0 && at(&code, i - 1) == "type" {
                // type 名前 [<…>] = {
                let mut j = i + 1;
                if at(&code, j) == "<" {
                    j = skip_angle(&code, j)?;
                }
                if at(&code, j) != "=" || at(&code, j + 1) != "{" {
                    return None;
                }
                j + 1
            } else if i > 0 && matches!(at(&code, i - 1), "class" | "interface") {
                body_open(&code, i + 1)?
            } else {
                return None;
            };
            Some(typescript(&code, open))
        }
        "rust" => {
            let code = clex::code(&super::rust::lex_pub(src));
            let i = find_name(&code, name, line)?;
            if i == 0 || at(&code, i - 1) != "struct" {
                return None;
            }
            let mut j = i + 1;
            if at(&code, j) == "<" {
                j = skip_angle(&code, j)?;
            }
            if at(&code, j) == "where" {
                while j < code.len() && at(&code, j) != "{" && at(&code, j) != ";" {
                    j += 1;
                }
            }
            if at(&code, j) != "{" {
                return None; // タプル構造体・単位構造体
            }
            Some(rust(&code, j))
        }
        _ => None,
    }
}

/// 項目を読める言語か。
pub fn supported(lang: &str) -> bool {
    matches!(lang, "go" | "java" | "typescript" | "python" | "rust")
}

fn at(code: &[Token], i: usize) -> &str {
    code.get(i).filter(|t| matches!(t.kind, Kind::Ident | Kind::Punct)).map(|t| t.text.as_str()).unwrap_or("")
}

/// 型の名前の語の位置。line の行にある、その名前の最初の語。
fn find_name(code: &[Token], name: &str, line: usize) -> Option<usize> {
    code.iter().position(|t| t.kind == Kind::Ident && t.text == name && t.line == line)
}

/// 開き括弧 code[i] に対応する閉じ括弧の次の位置。
fn skip_group(code: &[Token], i: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (k, t) in code.iter().enumerate().skip(i) {
        if t.kind != Kind::Punct {
            continue;
        }
        match t.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth == 0 {
                    return Some(k + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// < に対応する > の次の位置（=> と -> の > は数えない）。
fn skip_angle(code: &[Token], i: usize) -> Option<usize> {
    let mut depth = 0i32;
    for k in i..code.len() {
        match at(code, k) {
            "<" => depth += 1,
            ">" if !matches!(at(code, k.wrapping_sub(1)), "=" | "-") => {
                depth -= 1;
                if depth == 0 {
                    return Some(k + 1);
                }
            }
            "{" | ";" => return None,
            _ => {}
        }
    }
    None
}

/// 名前の後ろ（型引数・extends・implements など）を飛ばし、本体の { の位置を返す。
fn body_open(code: &[Token], from: usize) -> Option<usize> {
    let mut k = from;
    while k < code.len() {
        match at(code, k) {
            "{" => return Some(k),
            ";" => return None,
            "(" | "[" => k = skip_group(code, k)?,
            _ => k += 1,
        }
    }
    None
}

/// 本体（open の { から対応する } まで）の中身を、深さ 1 の語の範囲として返す。
/// split が真を返す深さ 1 の記号で区切る。深さ 1 の { … } は、区切りとして飛ばす（メソッドの本体など）。
fn entries(code: &[Token], open: usize, split: &dyn Fn(&Token, &Token) -> bool) -> Vec<Vec<Token>> {
    let mut out = vec![];
    let mut cur: Vec<Token> = vec![];
    let mut depth = 0i32;
    let mut k = open + 1;
    while k < code.len() {
        let t = &code[k];
        if t.kind == Kind::Punct {
            match t.text.as_str() {
                "}" if depth == 0 => break,
                "{" if depth == 0 => {
                    // 深さ 1 のブロック（メソッドの本体・入れ子の型）。そこまでを 1 つにして飛ばす
                    cur.push(Token::new(Kind::Punct, "{}", t.line));
                    out.push(std::mem::take(&mut cur));
                    match skip_group(code, k) {
                        Some(n) => k = n,
                        None => break,
                    }
                    continue;
                }
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                _ => {}
            }
        }
        let prev = cur.last().cloned().unwrap_or_else(|| Token::new(Kind::Punct, "", t.line));
        if depth == 0 && split(&prev, t) {
            if t.kind == Kind::Punct && matches!(t.text.as_str(), ";" | ",") {
                out.push(std::mem::take(&mut cur));
            } else {
                out.push(std::mem::take(&mut cur));
                cur.push(t.clone());
            }
        } else {
            cur.push(t.clone());
        }
        k += 1;
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out.into_iter().filter(|e| !e.is_empty()).collect()
}

fn is_punct(t: &Token, s: &str) -> bool {
    t.kind == Kind::Punct && t.text == s
}

/// Go の構造体の本体。行か ; ごとに、`名前[, 名前] 型 [タグ]`。埋め込み（型だけ）は読まない。
fn go(code: &[Token], open: usize) -> Vec<FieldDecl> {
    let mut out = vec![];
    let split = |prev: &Token, t: &Token| is_punct(t, ";") || (!prev.text.is_empty() && t.line > prev.line);
    for e in entries(code, open, &split) {
        let mut names = vec![];
        let mut k = 0;
        while k < e.len() && e[k].kind == Kind::Ident {
            names.push(&e[k]);
            if k + 1 < e.len() && is_punct(&e[k + 1], ",") {
                k += 2;
            } else {
                k += 1;
                break;
            }
        }
        // 名前の後ろに型が無ければ埋め込み
        if names.is_empty() || k >= e.len() || is_punct(&e[k], "{}") {
            continue;
        }
        let tag = e.last().filter(|t| t.kind == Kind::String).map(|t| t.text.as_str()).unwrap_or("");
        let wire = go_json_tag(tag);
        if wire.as_deref() == Some("-") {
            continue;
        }
        for n in names {
            out.push(FieldDecl { name: n.text.clone(), wire: if names_single(&wire) { wire.clone().unwrap_or_default() } else { String::new() }, line: n.line });
        }
    }
    out
}

fn names_single(w: &Option<String>) -> bool {
    w.as_ref().is_some_and(|s| !s.is_empty())
}

/// Go のタグから json の名前を読む（json:"名前,omitempty" の 名前）。
fn go_json_tag(tag: &str) -> Option<String> {
    let i = tag.find("json:\"")?;
    let rest = &tag[i + 6..];
    let v = &rest[..rest.find('"')?];
    Some(v.split(',').next().unwrap_or("").to_string())
}

/// 注釈（@名前 か @名前(…)）を飛ばし、送受信の名前を書く注釈があれば、その名前を返す。
fn java_annotations(e: &[Token], mut k: usize) -> (usize, String) {
    let mut wire = String::new();
    while k < e.len() && is_punct(&e[k], "@") {
        let mut j = k + 1;
        let mut ann = String::new();
        while j < e.len() && (e[j].kind == Kind::Ident || is_punct(&e[j], ".")) {
            ann = e[j].text.clone();
            j += 1;
        }
        if j < e.len() && is_punct(&e[j], "(") {
            let end = skip_group(e, j).unwrap_or(e.len());
            if matches!(ann.as_str(), "JsonProperty" | "SerializedName" | "JsonbProperty")
                && let Some(s) = e[j..end].iter().find(|t| t.kind == Kind::String)
            {
                wire = s.text.clone();
            }
            j = end;
        }
        k = j;
    }
    (k, wire)
}

/// Java のクラス・インターフェースの本体。; で終わる宣言のうち、( を含まず、static でないもの。
fn java_class(code: &[Token], open: usize) -> Vec<FieldDecl> {
    let mut out = vec![];
    let split = |_: &Token, t: &Token| is_punct(t, ";");
    for e in entries(code, open, &split) {
        if e.last().is_some_and(|t| is_punct(t, "{}")) {
            continue; // メソッド・初期化・入れ子の型
        }
        let (k, wire) = java_annotations(&e, 0);
        let decl: Vec<&Token> = e[k..].iter().take_while(|t| !is_punct(t, "=")).collect();
        if decl.iter().any(|t| is_punct(t, "(") || (t.kind == Kind::Ident && t.text == "static")) {
            continue;
        }
        if let Some(n) = decl.iter().rev().find(|t| t.kind == Kind::Ident)
            && decl.len() >= 2
        {
            out.push(FieldDecl { name: n.text.clone(), wire, line: n.line });
        }
    }
    out
}

/// Java のレコードの部品（record 名前(型 名前, …)）。
fn java_record(code: &[Token], open: usize) -> Vec<FieldDecl> {
    let mut out = vec![];
    let Some(end) = skip_group(code, open) else { return out };
    let inner = &code[open + 1..end - 1];
    let mut parts: Vec<Vec<Token>> = vec![vec![]];
    let mut depth = 0i32;
    for t in inner {
        if t.kind == Kind::Punct {
            match t.text.as_str() {
                "(" | "[" | "<" => depth += 1,
                ")" | "]" | ">" => depth -= 1,
                "," if depth == 0 => {
                    parts.push(vec![]);
                    continue;
                }
                _ => {}
            }
        }
        parts.last_mut().unwrap().push(t.clone());
    }
    for p in parts {
        let (k, wire) = java_annotations(&p, 0);
        if let Some(n) = p[k..].iter().rev().find(|t| t.kind == Kind::Ident) {
            out.push(FieldDecl { name: n.text.clone(), wire, line: n.line });
        }
    }
    out
}

/// TypeScript のインターフェース・クラス・型の本体。`[修飾] 名前[?]: 型`。メソッドは読まない。
fn typescript(code: &[Token], open: usize) -> Vec<FieldDecl> {
    let mut out = vec![];
    let split = |prev: &Token, t: &Token| is_punct(t, ";") || is_punct(t, ",") || (!prev.text.is_empty() && t.line > prev.line && !is_punct(prev, ":") && !is_punct(prev, "|") && !is_punct(prev, "&"));
    const MODIFIERS: &[&str] = &["readonly", "public", "private", "protected", "declare", "override", "abstract"];
    for e in entries(code, open, &split) {
        let mut k = 0;
        while k < e.len() && is_punct(&e[k], "@") {
            // デコレーター
            k += 2;
            if k < e.len() && is_punct(&e[k], "(") {
                k = skip_group(&e, k).unwrap_or(e.len());
            }
        }
        if e.get(k).is_some_and(|t| t.kind == Kind::Ident && t.text == "static") {
            continue;
        }
        while k + 1 < e.len() && e[k].kind == Kind::Ident && MODIFIERS.contains(&e[k].text.as_str()) {
            k += 1;
        }
        let Some(n) = e.get(k).filter(|t| matches!(t.kind, Kind::Ident | Kind::String)) else { continue };
        let mut j = k + 1;
        if e.get(j).is_some_and(|t| is_punct(t, "?") || is_punct(t, "!")) {
            j += 1;
        }
        if e.get(j).is_some_and(|t| is_punct(t, ":")) || (e.get(j).is_some_and(|t| is_punct(t, "=")) && !e.iter().any(|t| is_punct(t, "{}"))) {
            out.push(FieldDecl { name: n.text.clone(), wire: String::new(), line: n.line });
        }
    }
    out
}

/// Rust の構造体の本体。, ごとに `[#[…]] [pub[(…)]] 名前: 型`。
fn rust(code: &[Token], open: usize) -> Vec<FieldDecl> {
    let mut out = vec![];
    let Some(end) = skip_group(code, open) else { return out };
    let inner = &code[open + 1..end - 1];
    let mut parts: Vec<Vec<Token>> = vec![vec![]];
    let mut depth = 0i32;
    for (k, t) in inner.iter().enumerate() {
        if t.kind == Kind::Punct {
            match t.text.as_str() {
                "(" | "[" | "{" | "<" => depth += 1,
                ">" if k > 0 && matches!(inner[k - 1].text.as_str(), "-" | "=") => {}
                ")" | "]" | "}" | ">" => depth -= 1,
                "," if depth == 0 => {
                    parts.push(vec![]);
                    continue;
                }
                _ => {}
            }
        }
        parts.last_mut().unwrap().push(t.clone());
    }
    for p in parts {
        let mut k = 0;
        let mut wire = String::new();
        while k < p.len() && is_punct(&p[k], "#") {
            let end = if k + 1 < p.len() && is_punct(&p[k + 1], "[") { skip_group(&p, k + 1).unwrap_or(p.len()) } else { k + 1 };
            let attr = &p[k..end];
            if attr.iter().any(|t| t.kind == Kind::Ident && t.text == "serde")
                && let Some(r) = attr.iter().position(|t| t.kind == Kind::Ident && t.text == "rename")
                && let Some(s) = attr[r..].iter().find(|t| t.kind == Kind::String)
            {
                wire = s.text.clone();
            }
            k = end;
        }
        if p.get(k).is_some_and(|t| t.text == "pub") {
            k += 1;
            if p.get(k).is_some_and(|t| is_punct(t, "(")) {
                k = skip_group(&p, k).unwrap_or(p.len());
            }
        }
        if let Some(n) = p.get(k).filter(|t| t.kind == Kind::Ident)
            && p.get(k + 1).is_some_and(|t| is_punct(t, ":"))
        {
            out.push(FieldDecl { name: n.text.trim_start_matches("r#").to_string(), wire, line: n.line });
        }
    }
    out
}

/// Python のクラスの本体。クラスの直下の `名前: 型 [= 既定値]`（dataclass・pydantic・TypedDict の書き方）。
fn python(src: &str, line: usize) -> Option<Vec<FieldDecl>> {
    let lines: Vec<&str> = src.lines().collect();
    let head = lines.get(line.checked_sub(1)?)?;
    if !head.trim_start().starts_with("class ") {
        return None;
    }
    let indent = |s: &str| s.len() - s.trim_start().len();
    let base = indent(head);
    let mut body: Option<usize> = None;
    let mut out = vec![];
    let mut in_doc: Option<&str> = None;
    let re_alias = regex::Regex::new(r#"alias\s*=\s*["']([^"']+)["']"#).unwrap();
    for (n, l) in lines.iter().enumerate().skip(line) {
        let t = l.trim();
        if let Some(q) = in_doc {
            if t.contains(q) {
                in_doc = None;
            }
            continue;
        }
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let ind = indent(l);
        if ind <= base {
            break;
        }
        let b = *body.get_or_insert(ind);
        if ind != b {
            continue;
        }
        for q in ["\"\"\"", "'''"] {
            if let Some(rest) = t.strip_prefix(q) {
                if !rest.contains(q) {
                    in_doc = Some(q);
                }
            }
        }
        if in_doc.is_some() || t.starts_with("\"\"\"") || t.starts_with("'''") {
            continue;
        }
        let name: String = t.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if name.is_empty() || name.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            continue;
        }
        let rest = t[name.len()..].trim_start();
        if !rest.starts_with(':') || rest.starts_with(":=") {
            continue;
        }
        if matches!(name.as_str(), "def" | "class" | "async" | "if" | "for" | "while" | "with" | "try" | "else" | "elif" | "except" | "finally") {
            continue;
        }
        let wire = re_alias.captures(rest).map(|c| c[1].to_string()).unwrap_or_default();
        out.push(FieldDecl { name, wire, line: n + 1 });
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(fs: &[FieldDecl]) -> Vec<(String, String)> {
        fs.iter().map(|f| (f.name.clone(), f.wire.clone())).collect()
    }
    fn p(xs: &[(&str, &str)]) -> Vec<(String, String)> {
        xs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn go_struct_fields_and_json_tags() {
        let src = "package acl\n\ntype AuthorizeRequest struct {\n\tOrderID string `json:\"order_id\"`\n\tAmount, Fee int64\n\tSecret string `json:\"-\"`\n\tBase\n\tNested struct {\n\t\tX int\n\t}\n}\n\ntype Alias = int\n";
        let fs = read("go", src, "AuthorizeRequest", 3).unwrap();
        assert_eq!(names(&fs), p(&[("OrderID", "order_id"), ("Amount", ""), ("Fee", ""), ("Nested", "")]));
        assert_eq!(fs[0].line, 4);
        assert_eq!(read("go", src, "Alias", 13), None);
    }

    #[test]
    fn java_class_and_record() {
        let src = "package a;\npublic class Req extends Base implements X {\n  private static final int MAX = 1;\n  @JsonProperty(\"order_id\")\n  private String orderId;\n  private Map<String, List<Integer>> items = new HashMap<>();\n  public Req() { this.orderId = \"\"; }\n  public String getOrderId() { return orderId; }\n  abstract void run(int a);\n  class Inner { int z; }\n}\nrecord Res(@JsonProperty(\"approval_code\") String code, long amount) {}\n";
        assert_eq!(names(&read("java", src, "Req", 2).unwrap()), p(&[("orderId", "order_id"), ("items", "")]));
        assert_eq!(names(&read("java", src, "Res", 12).unwrap()), p(&[("code", "approval_code"), ("amount", "")]));
    }

    #[test]
    fn typescript_interface_class_and_type() {
        let src = "export interface Req {\n  orderId: string;\n  readonly amount?: number\n  'currency-code': string,\n  callback(x: number): void;\n  handler: (x: number) => void;\n}\nexport class C {\n  private id!: string;\n  static VERSION = 1;\n  count = 0;\n  constructor(a: number) { this.id = ''; }\n  run(): void {}\n}\ntype T = { a: string; b: {\n  c: number } }\n";
        assert_eq!(names(&read("typescript", src, "Req", 1).unwrap()), p(&[("orderId", ""), ("amount", ""), ("currency-code", ""), ("handler", "")]));
        assert_eq!(names(&read("typescript", src, "C", 8).unwrap()), p(&[("id", ""), ("count", "")]));
        assert_eq!(names(&read("typescript", src, "T", 15).unwrap()), p(&[("a", ""), ("b", "")]));
    }

    #[test]
    fn rust_struct_fields_and_serde_rename() {
        let src = "#[derive(Deserialize)]\npub struct Req<'a, T> where T: Clone {\n    #[serde(rename = \"order_id\")]\n    pub order_id_x: &'a str,\n    pub(crate) amount: Vec<Option<T>>,\n    r#type: String,\n    f: fn(i32) -> i32,\n}\npub struct Tuple(i32);\n";
        assert_eq!(names(&read("rust", src, "Req", 2).unwrap()), p(&[("order_id_x", "order_id"), ("amount", ""), ("type", ""), ("f", "")]));
        assert_eq!(read("rust", src, "Tuple", 9), None);
    }

    #[test]
    fn python_class_annotations() {
        let src = "class Req(BaseModel):\n    \"\"\"説明\n    note: これは項目ではない\n    \"\"\"\n    order_id: str = Field(alias=\"orderId\")\n    amount: int = 0\n    MAX = 3\n\n    def total(self) -> int:\n        x: int = 1\n        return x\n\nclass Other:\n    y: int\n";
        assert_eq!(names(&read("python", src, "Req", 1).unwrap()), p(&[("order_id", "orderId"), ("amount", "")]));
        assert_eq!(names(&read("python", src, "Other", 13).unwrap()), p(&[("y", "")]));
    }
}

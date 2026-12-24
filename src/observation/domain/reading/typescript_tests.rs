//! TypeScript のテスト（describe・it・test の呼び出し）と、受入基準の ID。

use std::collections::BTreeSet;

use super::collector::{FactCollector, SourceFile};
use super::token::{Token, TokenKind};
use super::typescript_modules::EXTENSIONS;
use crate::foundation::domain::path::base;
use crate::observation::domain::acceptance_id::{AcceptanceId, ids_in_texts};

/// 名前が `.test.ts`・`.spec.ts` などで終わるか、`__tests__` フォルダーの中のファイル。
pub fn is_test_file(path: &str) -> bool {
    let named = |x: &&str| base(path).ends_with(&format!(".test{x}")) || base(path).ends_with(&format!(".spec{x}"));
    EXTENSIONS.iter().any(|x| named(&x)) || format!("/{path}").contains("/__tests__/")
}

/// 開いている describe。
struct Suite {
    ids: BTreeSet<AcceptanceId>,
    /// 呼び出しの `(` の位置
    open: usize,
}

/// テストの名前と、直前のコメントに書かれた ID を読む。describe の ID は、中のすべてのテストに付ける。
pub fn read(out: &mut FactCollector, file: &SourceFile, tokens: &[Token]) {
    let mut comments: Vec<&str> = vec![];
    let mut suites: Vec<Suite> = vec![];
    let mut open_parentheses: Vec<usize> = vec![];
    let mut last_line = 0;
    for (i, t) in tokens.iter().enumerate() {
        if t.kind == TokenKind::Comment {
            // 行末のコメントは、その行のもので、次のテストのものではない
            if t.line != last_line {
                comments.push(&t.text);
            }
            continue;
        }
        last_line = t.line;
        if t.is_symbol("(") {
            open_parentheses.push(i);
        } else if t.is_symbol(")") {
            let open = open_parentheses.pop();
            suites.pop_if(|suite| Some(suite.open) == open);
        } else if let Some(call) = test_call(tokens, i) {
            let name = &tokens[call.open + 1].text;
            comments.push(name);
            let mut ids = ids_in_texts(&comments);
            if call.is_suite {
                suites.push(Suite { ids, open: call.open });
            } else {
                ids.extend(suites.iter().flat_map(|s| s.ids.iter().cloned()));
                out.tested(ids, name, file, t.line);
            }
        }
        comments.clear();
    }
}

struct TestCall {
    /// 名前の前の `(` の位置
    open: usize,
    is_suite: bool,
}

/// i 番目から始まる describe・it・test の呼び出し。
/// `it.only`・`test.describe`（Playwright）と、引数を取る `it.each([…])`・``it.each`…` ``・`it.skipIf(…)` も読む。
fn test_call(tokens: &[Token], i: usize) -> Option<TestCall> {
    let word = |i: usize| tokens.get(i).filter(|t| t.is_identifier()).map(|t| t.text.as_str());
    let is = |i: usize, text: &str| tokens.get(i).is_some_and(|t| t.is_symbol(text));
    let head = word(i).filter(|w| matches!(*w, "describe" | "it" | "test"))?;
    // 正規表現の /x/.test("abc") などはテストではない
    let is_method = i > 0 && is(i - 1, ".");
    if is_method && !(i > 1 && matches!(word(i - 2), Some("Deno" | "QUnit" | "t"))) {
        return None;
    }
    let mut is_suite = head == "describe";
    let mut next = i + 1;
    while is(next, ".") {
        let method = word(next + 1)?;
        is_suite |= method == "describe";
        next += 2;
        if matches!(method, "each" | "for" | "skipIf" | "runIf") {
            next = if is(next, "(") { after_parentheses(tokens, next) } else { next + 1 };
        }
    }
    let has_name = tokens.get(next + 1).is_some_and(|t| matches!(t.kind, TokenKind::String | TokenKind::Template));
    (is(next, "(") && has_name).then_some(TestCall { open: next, is_suite })
}

/// open の `(` に対応する `)` の次の位置。
fn after_parentheses(tokens: &[Token], open: usize) -> usize {
    let mut depth = 0i32;
    for (i, t) in tokens.iter().enumerate().skip(open) {
        if t.is_symbol("(") {
            depth += 1;
        } else if t.is_symbol(")") {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        }
    }
    tokens.len()
}

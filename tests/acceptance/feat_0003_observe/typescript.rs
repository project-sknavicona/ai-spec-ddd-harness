//! TypeScript と Vue の読み方。

use super::observing::{A_AND_B, field, project, see, telescope};
use crate::support::Workspace;

const READER: &str = "lang: typescript, by: telescope, tsconfig: tsconfig.json";

fn typescript(files: &[(&str, &str)]) -> Workspace {
    project(&field(&[READER], A_AND_B), files)
}

#[test]
fn ac_0003_30_ts_depends() {
    let tsconfig = r#"{
  // コメント
  "compilerOptions": { "baseUrl": ".", /* 別名 */ "paths": { "@i/*": ["src/a/infra/*"], }, },
}
"#;
    let source = r#"import { G } from "@i/g";
import type { M } from "./m.js";
export * from "./idx";
import React from "react";
const m = require("./m");
import { P } from "src/b/domain/p";
const s = "import q from './m'";
export class C {}
interface I {}
type T = string;
enum E { A }
"#;
    let o = telescope(&typescript(&[
        ("tsconfig.json", tsconfig),
        ("src/a/domain/o.ts", source),
        ("src/a/infra/g.ts", ""),
        ("src/a/domain/m.ts", ""),
        ("src/a/domain/idx/index.ts", ""),
        ("src/b/domain/p.ts", ""),
    ]));
    let want = [
        "src/a/domain/o.ts src/a/infra/g.ts infrastructure",
        "src/a/domain/o.ts src/a/domain/m.ts domain",
        "src/a/domain/o.ts src/a/domain/idx/index.ts domain",
        "src/a/domain/o.ts src/b/domain/p.ts domain",
    ];
    o.expect("depends_on", "subject target to_layer", &want);
    o.expect("declares_type", "name", &["C", "I", "T", "E"]);

    // 書き方ごとに行き先を別のファイルにし、文字列とコメントの中の import も実在のファイルに向けた案件
    let source = r#"import type { M } from "./typed.js";
const m = require("./required");
const s = "import q from './in_text'";
// import c from "./in_line";
/*
import d from "./in_block";
*/
"#;
    let mut files = vec![("tsconfig.json", tsconfig), ("src/a/domain/o.ts", source)];
    let targets = ["src/a/domain/typed.ts", "src/a/domain/required.ts", "src/a/domain/in_text.ts", "src/a/domain/in_line.ts", "src/a/domain/in_block.ts"];
    files.extend(targets.map(|path| (path, "")));
    let want = ["src/a/domain/typed.ts src/a/domain/o.ts:1", "src/a/domain/required.ts src/a/domain/o.ts:2"];
    telescope(&typescript(&files)).expect("depends_on", "target source", &want);
}

#[test]
fn ac_0003_31_ts_unread() {
    let source = "const s = f();\n\n\n\nimport a from \"@i/none\";\nimport b from \"./none\";\n\n\nrequire(s);\nimport(s);\n";
    let tsconfig = r#"{"compilerOptions": {"baseUrl": ".", "paths": {"@i/*": ["src/a/infra/*"]}}}"#;
    let o = telescope(&typescript(&[("tsconfig.json", tsconfig), ("src/a/domain/o.ts", source)]));
    o.expect_unobserved(&[
        "src/a/domain/o.ts:5 の import @i/none｜tsconfig.json のパスの別名 @i/* で解決できない",
        "src/a/domain/o.ts:6 の import ./none｜読み込む先のファイルが検査範囲に無い",
        "src/a/domain/o.ts:9 の require｜読み込む先が変数で、ソースから決まらない",
        "src/a/domain/o.ts:10 の import(…)｜読み込む先が変数で、ソースから決まらない",
    ]);
    let o = telescope(&typescript(&[("tsconfig.json", r#"{"compilerOptions": [1]}"#), ("src/a/domain/o.ts", "")]));
    o.expect_unobserved(&["tsconfig.json｜tsconfig.json を読めない（パスの別名を解決できない）"]);
}

#[test]
fn ac_0003_32_ts_vue() {
    let vue = r#"<template>
  <p>import { X } from "../infra/x"</p>
</template>

<script setup lang="ts">
import { list } from "@/api/books";
import BookRow from "./BookRow.vue";
interface Props { id: string }
</script>
"#;
    let field = field(
        &["lang: typescript, by: telescope, tsconfig: frontend/tsconfig.app.json"],
        "\n    - { match: \"frontend/src/**\", context: a, layer: domain }",
    );
    let o = telescope(&project(
        &field,
        &[
            ("frontend/tsconfig.app.json", r#"{"compilerOptions": {"baseUrl": ".", "paths": {"@/*": ["src/*"]}}}"#),
            ("frontend/src/a/domain/BookList.vue", vue),
            ("frontend/src/a/domain/BookRow.vue", "<template></template>\n"),
            ("frontend/src/api/books.ts", ""),
        ],
    ));
    let list = "frontend/src/a/domain/BookList.vue";
    let want = [format!("{list} frontend/src/api/books.ts"), format!("{list} frontend/src/a/domain/BookRow.vue")];
    o.expect("depends_on", "subject target", &[&want[0], &want[1]]);
    o.expect("declares_type", "name", &["Props"]);
    o.expect_unobserved(&[]);
}

#[test]
fn ac_0003_33_ts_test() {
    let source = r#"describe("AC@0001-01 opt", () => {
  it("in1", () => {});
  it("in2", () => { render(<p>Don't</p>); });
});
it("outside", () => {}); // AC@0001-09
it("next", () => {});
it.each([[1, (2)]])("AC@0001-02の確認 %i", () => {});
// AC@0001-03
test.each`a|b`("table", () => {});
it.only("テストAC@0001-04", () => {});
test.describe("AC@0001-05", () => {
  test("pw", () => {});
});
/x/.test("AC@0009-02");
Deno.test("AC@0001-07", () => {});
QUnit.test("AC@0001-10", () => {});
t.test("AC@0001-11", () => {});
it("ac_0001_08 low", () => {});
"#;
    let o = see("typescript", &[("src/a/domain/a.test.tsx", source)]);
    o.expect(
        "tested_by",
        "subject test",
        &[
            "AC@0001-01 in1",
            "AC@0001-01 in2",
            "AC@0001-02 AC@0001-02の確認 %i",
            "AC@0001-03 table",
            "AC@0001-04 テストAC@0001-04",
            "AC@0001-05 pw",
            "AC@0001-07 AC@0001-07",
            "AC@0001-10 AC@0001-10",
            "AC@0001-11 AC@0001-11",
        ],
    );
}

#[test]
fn ac_0003_34_ts_test_file() {
    let files = ["a.test.ts", "a.spec.tsx", "__tests__/b.ts", "c.ts", "test.ts"].map(|f| (f, "// AC@0001-01\nit(\"x\", () => {});\n"));
    see("typescript", &files).expect("tested_by", "file", &["a.test.ts", "a.spec.tsx", "__tests__/b.ts"]);
}

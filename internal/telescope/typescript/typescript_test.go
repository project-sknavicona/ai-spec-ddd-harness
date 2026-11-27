package typescript

import (
	"strings"
	"testing"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	tt "github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/telescopetest"
)

// TypeScript の読み取り：ファイルを部品にし、型の宣言（class・interface・type）・import の依存（相対・tsconfig の別名）・
// テストと受入基準の結び付き（describe・it・test の題とコメント）・変数で読み込む先を決める import の未観測を出す。
func TestObserve(t *testing.T) {
	root := tt.Write(t, map[string]string{
		"tsconfig.json": `{
  // コメントも書ける
  "compilerOptions": { "baseUrl": ".", "paths": { "@infra/*": ["src/payment/infrastructure/*"] } }
}`,
		"src/payment/domain/payment.ts": `import { Gateway } from "@infra/gateway";
import type { Money } from "./money";
import * as fs from "fs";
const s = "import { X } from '../infrastructure/x'";
export class Payment {}
export interface Approval {}
export type Amount = number;
export async function load(name: string) { return import(name); }
`,
		"src/payment/domain/money.ts":          "export class Money {}\n",
		"src/payment/infrastructure/gateway.ts": "const m = require('./' + 'x');\nexport class Gateway {}\n",
		"src/payment/domain/payment.test.ts": `import { Payment } from "./payment";

describe("AC-0001-01 承認", () => {
  it("approves total", () => {});
  test("AC-0001-02 rounds", () => {});
});

// AC-0001-03
it("plain", () => {});
const helper = () => "AC-0009-09";
`,
	})
	sc := tt.Scope(root, []string{"src/**"}, "src/payment/domain/**=payment/domain", "src/payment/infrastructure/**=payment/infrastructure")
	facts, unread := Observe(sc, spec.Reader{Lang: "typescript", By: "telescope", Tsconfig: "tsconfig.json"}, "0.1.0")
	lines := tt.Lines(facts)
	tt.Has(t, lines, "is_unit", "src/payment/domain/payment.ts", "layer=domain")
	tt.Has(t, lines, "declares_type", "src/payment/domain/payment.ts.Payment")
	tt.Has(t, lines, "declares_type", "src/payment/domain/payment.ts.Approval")
	tt.Has(t, lines, "declares_type", "src/payment/domain/payment.ts.Amount")
	tt.Has(t, lines, "depends_on", "src/payment/domain/payment.ts", "target=src/payment/infrastructure/gateway.ts", "to_layer=infrastructure") // tsconfig の別名
	tt.Has(t, lines, "depends_on", "src/payment/domain/payment.ts", "target=src/payment/domain/money.ts")                                     // import type も依存
	tt.None(t, lines, "depends_on", "target=src/payment/infrastructure/x.ts")                                                                // 文字列の中の import は読まない
	// describe の題の ID は、中の it・test すべてに付く
	tt.Has(t, lines, "tested_by", "AC-0001-01", "test=approves", "total")
	tt.Has(t, lines, "tested_by", "AC-0001-02", "test=AC-0001-02", "rounds")
	tt.Has(t, lines, "tested_by", "AC-0001-03", "test=plain")
	tt.None(t, lines, "tested_by", "AC-0009-09")
	un := strings.Join(tt.Unread(unread), "\n")
	for _, want := range []string{"payment.ts:8 の import(…)：読み込む先が変数", "gateway.ts:1 の require：読み込む先が変数"} {
		if !strings.Contains(un, want) {
			t.Errorf("%s がありません:\n%s", want, un)
		}
	}
}

// Vue の単一ファイル部品（.vue）：<script> の中だけを TypeScript として読む。<template> の中の import のような文字は読まない。
func TestObserveVue(t *testing.T) {
	root := tt.Write(t, map[string]string{
		"frontend/tsconfig.app.json": `{ "compilerOptions": { "baseUrl": ".", "paths": { "@/*": ["src/*"] } } }`,
		"frontend/src/components/BookList.vue": `<template>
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
`,
		"frontend/src/components/BookRow.vue": "<script lang=\"ts\">\nexport default {}\n</script>\n",
		"frontend/src/api/books.ts":            "export async function listBooks() { return []; }\n",
		"frontend/src/components/BookList.test.ts": `import { mount } from "@vue/test-utils";
import BookList from "./BookList.vue";
// AC-0001-01
it("lists books", () => {});
`,
	})
	sc := tt.Scope(root, []string{"frontend/src/**"}, "frontend/src/components/**=reading/ui", "frontend/src/api/**=reading/infrastructure")
	facts, unread := Observe(sc, spec.Reader{Lang: "typescript", By: "telescope", Tsconfig: "frontend/tsconfig.app.json"}, "0.1.0")
	lines := tt.Lines(facts)
	tt.Has(t, lines, "is_unit", "frontend/src/components/BookList.vue", "layer=ui")
	tt.Has(t, lines, "depends_on", "frontend/src/components/BookList.vue", "target=frontend/src/api/books.ts", "to_layer=infrastructure")
	tt.Has(t, lines, "depends_on", "frontend/src/components/BookList.vue", "target=frontend/src/components/BookRow.vue")
	tt.Has(t, lines, "declares_type", "frontend/src/components/BookList.vue.Props")
	tt.None(t, lines, "depends_on", "target=frontend/src/infra/x.ts")
	tt.Has(t, lines, "tested_by", "AC-0001-01", "test=lists", "books")
	for _, u := range tt.Unread(unread) {
		if strings.Contains(u, "BookList.vue") {
			t.Errorf("BookList.vue に未観測があります：%s", u)
		}
	}
}

package golang

import (
	"strings"
	"testing"

	tt "github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/telescopetest"
)

// Go の読み取り：パッケージを部品にし、型の宣言・リポジトリの中への import の依存・テストと受入基準の結び付き・
// 構文として読めないファイルの未観測を出す。
func TestObserve(t *testing.T) {
	root := tt.Write(t, map[string]string{
		"go.mod": "module example.com/shop\n\ngo 1.22\n",
		"src/ordering/domain/order.go": `package domain

import (
	"fmt"
	infra "example.com/shop/src/ordering/infrastructure"
)

type Order struct{ repo infra.Repo }
type Money int64

func (o Order) String() string { return fmt.Sprint(o.repo) }
`,
		"src/ordering/infrastructure/repo.go": "package infrastructure\n\ntype Repo struct{}\n",
		"src/ordering/domain/order_test.go": `package domain

import "testing"

// AC-0001-01 と AC-0001-02
func TestOrder(t *testing.T) {}

func TestAC_0001_03_Rounding(t *testing.T) {}

func helper() {} // AC-0009-09
`,
		"src/broken/x.go": "package x\nfunc {\n",
	})
	sc := tt.Scope(root, []string{"src/**"}, "src/ordering/domain/**=ordering/domain", "src/ordering/infrastructure/**=ordering/infrastructure", "src/broken/**=x/domain")
	facts, unread := Observe(sc, "0.1.0")
	lines := tt.Lines(facts)
	tt.Has(t, lines, "is_package", "src/ordering/domain", "layer=domain")
	tt.Has(t, lines, "declares_type", "src/ordering/domain.Order")
	tt.Has(t, lines, "declares_type", "src/ordering/domain.Money")
	tt.Has(t, lines, "depends_on", "src/ordering/domain", "target=src/ordering/infrastructure", "to_layer=infrastructure")
	tt.None(t, lines, "depends_on", "target=fmt") // 標準ライブラリは依存にしない
	tt.Has(t, lines, "tested_by", "AC-0001-01", "test=TestOrder")
	tt.Has(t, lines, "tested_by", "AC-0001-02", "test=TestOrder")
	tt.Has(t, lines, "tested_by", "AC-0001-03", "test=TestAC_0001_03_Rounding")
	tt.None(t, lines, "tested_by", "AC-0009-09") // Test で始まらない関数は読まない
	if un := strings.Join(tt.Unread(unread), "\n"); !strings.Contains(un, "src/broken/x.go：Go の構文として読めない") {
		t.Errorf("読めないファイルの未観測がありません:\n%s", un)
	}
}

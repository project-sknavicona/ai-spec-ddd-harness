package python

import (
	"strings"
	"testing"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
	tt "github.com/project-sknavicona/ai-spec-ddd-harness/internal/telescope/telescopetest"
)

func probe(t *testing.T, files map[string]string, places ...string) ([]string, string) {
	root := tt.Write(t, files)
	sc := tt.Scope(root, []string{"src/**"}, places...)
	facts, unread := Observe(sc, spec.Reader{Lang: "python", By: "telescope"}, "0.1.0")
	return tt.Lines(facts), strings.Join(tt.Unread(unread), "\n")
}

// Python の読み取り：ファイルを部品にし、クラスの宣言・import の依存（絶対・相対・from . import）・テストと受入基準の結び付き・
// 変数で読み込む先を決める import の未観測を出す。
func TestObserve(t *testing.T) {
	lines, un := probe(t, map[string]string{
		"src/settlement/__init__.py":        "",
		"src/settlement/domain/__init__.py": "",
		"src/settlement/domain/settlement.py": `"""精算"""
import os
from decimal import Decimal
from settlement.infrastructure.ledger import Ledger
from ..infrastructure import ledger as l2
from . import money


class Settlement:
    def total(self):
        s = "class NotAType: pass"
        return 0


def helper():
    pass
`,
		"src/settlement/domain/money.py":            "class Money:\n    pass\n",
		"src/settlement/infrastructure/__init__.py": "",
		"src/settlement/infrastructure/ledger.py": `import importlib

class Ledger:
    pass

def load(name):
    return importlib.import_module(name)
`,
		"src/settlement/domain/test_settlement.py": `# AC-0001-01
def test_floor():
    pass


def test_ac_0001_02_rounding():
    """端数"""


def test_doc():
    """AC-0001-03 の確かめ"""


class TestGroup:
    # AC-0001-04
    def test_in_class(self):
        pass


def helper_ac_0009_09():
    pass
`,
	}, "src/settlement/domain/**=settlement/domain", "src/settlement/infrastructure/**=settlement/infrastructure")
	tt.Has(t, lines, "is_unit", "src/settlement/domain/settlement.py", "layer=domain")
	tt.Has(t, lines, "declares_type", "src/settlement/domain/settlement.py.Settlement")
	tt.None(t, lines, "declares_type", "name=NotAType") // 文字列の中の class は読まない
	tt.Has(t, lines, "depends_on", "src/settlement/domain/settlement.py", "target=src/settlement/infrastructure/ledger.py", "to_layer=infrastructure")
	tt.Has(t, lines, "depends_on", "src/settlement/domain/settlement.py", "target=src/settlement/domain/money.py") // from . import money
	tt.None(t, lines, "depends_on", "target=os")                                                                   // 標準ライブラリは依存にしない
	tt.Has(t, lines, "tested_by", "AC-0001-01", "test=test_floor")
	tt.Has(t, lines, "tested_by", "AC-0001-02", "test=test_ac_0001_02_rounding")
	tt.Has(t, lines, "tested_by", "AC-0001-03", "test=test_doc")
	tt.Has(t, lines, "tested_by", "AC-0001-04", "test=test_in_class")
	tt.None(t, lines, "tested_by", "AC-0009-09") // test で始まらない関数は読まない
	if !strings.Contains(un, "ledger.py:7 の import_module") {
		t.Errorf("変数で読み込む import の未観測がありません:\n%s", un)
	}
}

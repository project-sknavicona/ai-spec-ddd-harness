package netcobol

import (
	"strings"
	"testing"

	"golang.org/x/text/encoding/japanese"
)

func sjis(t *testing.T, s string) []byte {
	b, err := japanese.ShiftJIS.NewEncoder().Bytes([]byte(s))
	if err != nil {
		t.Fatal(err)
	}
	return b
}

// 固定形式の 73 桁目以降は、バイトで数えて捨てる（日本語は 1 文字 2 桁）。
func TestNormalizeFixedColumns(t *testing.T) {
	head := sjis(t, "000100     DISPLAY \"請求書\".")
	line := append(head, []byte(strings.Repeat(" ", 72-len(head))+"CALL 'TAIL'")...)
	src := append(line, []byte("\n000200*    CALL 'COMMENT'.\n000300     CALL 'REAL'.\n000400-    'X'.\n")...)
	lines, err := Normalize(src, "shift_jis", "fixed")
	if err != nil {
		t.Fatal(err)
	}
	all := ""
	for _, l := range lines {
		all += l.Text + "\n"
	}
	if strings.Contains(all, "TAIL") || strings.Contains(all, "COMMENT") {
		t.Fatalf("73 桁目以降か注記行を読んでいます:\n%s", all)
	}
	if !strings.Contains(all, "請求書") || !strings.Contains(all, "CALL 'REAL'.X'.") {
		t.Fatalf("読むべき行がありません（継続行を含む）:\n%s", all)
	}
}

func TestReplacePartialWord(t *testing.T) {
	if got := replace("INSERT INTO :P:_HEADER", [][2]string{{":P:", "INV"}}); got != "INSERT INTO INV_HEADER" {
		t.Errorf("got %q", got)
	}
	if got := replace("MOVE WS-A TO WS-AB", [][2]string{{"WS-A", "WS-X"}}); got != "MOVE WS-X TO WS-AB" {
		t.Errorf("got %q", got)
	}
}

package signoff

import (
	"os/exec"
	"strings"
	"testing"
)

// git と同じブロブ ID になることを確かめる（git があるときだけ）。
func TestBlobIDMatchesGit(t *testing.T) {
	if _, err := exec.LookPath("git"); err != nil {
		t.Skip("git がありません")
	}
	content := "format: sdh/field@1\n日本語\n"
	cmd := exec.Command("git", "hash-object", "--stdin")
	cmd.Stdin = strings.NewReader(content)
	out, err := cmd.Output()
	if err != nil {
		t.Skip(err)
	}
	if got, want := BlobID([]byte(content)), strings.TrimSpace(string(out)); got != want {
		t.Errorf("BlobID = %s, git = %s", got, want)
	}
}

func TestParse(t *testing.T) {
	if _, _, err := Parse("feature"); err == nil {
		t.Error("ID の無い feature を受け付けました")
	}
	if _, _, err := Parse("field:X"); err == nil {
		t.Error("ID の付いた field を受け付けました")
	}
	if PreviousBundle("verify:FEAT-0001") != "feature:FEAT-0001" || PreviousBundle("feature:FEAT-0001") != "model" {
		t.Error("前の工程が違います")
	}
	if RecordPath(KindApproval, "feature:FEAT-0001") != "spec/approvals/feature-FEAT-0001.yaml" {
		t.Error("記録の置き場所が違います")
	}
}

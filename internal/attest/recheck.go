package attest

import (
	"crypto/sha256"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
)

// LoadReceipt は、コミットの受領証を読む。
func LoadReceipt(root, commit string) (*Receipt, error) {
	b, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(Dir), commit+".json"))
	if err != nil {
		return nil, err
	}
	var r Receipt
	if err := json.Unmarshal(b, &r); err != nil {
		return nil, fmt.Errorf("受領証を読めません: %v", err)
	}
	return &r, nil
}

// Pick は、受領証のテストから、決まった種で一部を選ぶ。種はコミットの ID から作るので、同じコミットなら同じ組が選ばれる。
// 全部を CI で流せない規模でも、手元の結果の偽りを見つけられるようにするため（04）。
func Pick(tests []string, commit string, n int) []string {
	sorted := append([]string{}, tests...)
	sort.Strings(sorted)
	if n >= len(sorted) {
		return sorted
	}
	type scored struct {
		name  string
		score uint64
	}
	var ss []scored
	for _, t := range sorted {
		h := sha256.Sum256([]byte(commit + "\x00" + t))
		ss = append(ss, scored{t, binary.BigEndian.Uint64(h[:8])})
	}
	sort.Slice(ss, func(i, j int) bool { return ss[i].score < ss[j].score })
	out := make([]string, 0, n)
	for _, s := range ss[:n] {
		out = append(out, s.name)
	}
	sort.Strings(out)
	return out
}

// RunFilter は、go test のコマンドに、選んだテストだけを流す -run を足す。go test でなければ false。
func RunFilter(command []string, tests []string) ([]string, bool) {
	if len(command) < 2 || command[0] != "go" || command[1] != "test" {
		return nil, false
	}
	var quoted []string
	for _, t := range tests {
		quoted = append(quoted, regexp.QuoteMeta(t))
	}
	out := []string{"go", "test"}
	skip := false
	for _, a := range command[2:] {
		if skip {
			skip = false
			continue
		}
		if a == "-run" {
			skip = true // 元の -run は外す
			continue
		}
		if strings.HasPrefix(a, "-run=") {
			continue
		}
		out = append(out, a)
	}
	// -run はパッケージの指定より前に置く
	pkgStart := len(out)
	for i := 2; i < len(out); i++ {
		if !strings.HasPrefix(out[i], "-") {
			pkgStart = i
			break
		}
	}
	filtered := append(append(append([]string{}, out[:pkgStart]...), "-run", "^("+strings.Join(quoted, "|")+")$"), out[pkgStart:]...)
	hasJSON := false
	for _, a := range filtered {
		if a == "-json" {
			hasJSON = true
		}
	}
	if !hasJSON {
		filtered = append(filtered[:2], append([]string{"-json"}, filtered[2:]...)...)
	}
	return filtered, true
}

// FindReceipt は、今のコミットの受領証を探す。受領証をコミットするとコミットの ID が変わるので、
// 今のコミットに無ければ、記録（受領証・審査・承認・受容）しか変えていないコミットをさかのぼって探す（最大 5 つ）。
func FindReceipt(root string, git func(args ...string) (string, error)) (*Receipt, string, error) {
	commit, err := git("rev-parse", "HEAD")
	if err != nil || strings.TrimSpace(commit) == "" {
		return nil, "", fmt.Errorf("git のコミットが無い")
	}
	commit = strings.TrimSpace(commit)
	for i := 0; i < 5; i++ {
		if r, err := LoadReceipt(root, commit); err == nil {
			return r, commit, nil
		}
		changed, err := git("diff", "--name-only", commit+"~1", commit)
		if err != nil {
			break
		}
		for _, f := range strings.Split(strings.TrimSpace(changed), "\n") {
			if f != "" && !recordPath(f) {
				return nil, "", fmt.Errorf("今のコミットのテストの受領証が無い（sdh attest で作り、コミットする）")
			}
		}
		prev, err := git("rev-parse", commit+"~1")
		if err != nil {
			break
		}
		commit = strings.TrimSpace(prev)
	}
	return nil, "", fmt.Errorf("今のコミットのテストの受領証が無い（sdh attest で作り、コミットする）")
}

func recordPath(f string) bool {
	return strings.HasPrefix(f, Dir+"/") || strings.HasPrefix(f, "spec/approvals/") || strings.HasPrefix(f, "spec/examinations/") || f == "spec/acceptances.yaml"
}

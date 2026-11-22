package check

import (
	"archive/tar"
	"bytes"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"sort"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/report"
)

// Snapshot は、git の基点（コミット・枝・タグ）の中身を一時フォルダーに取り出す。後片付けの関数も返す。
func Snapshot(root, ref string) (string, func(), error) {
	cmd := exec.Command("git", "-C", root, "archive", "--format=tar", ref)
	var out, errb bytes.Buffer
	cmd.Stdout, cmd.Stderr = &out, &errb
	if err := cmd.Run(); err != nil {
		return "", nil, fmt.Errorf("基点 %s を git から取り出せません: %s", ref, strings.TrimSpace(errb.String()))
	}
	dir, err := os.MkdirTemp("", "sdh-base-")
	if err != nil {
		return "", nil, err
	}
	cleanup := func() { os.RemoveAll(dir) }
	tr := tar.NewReader(&out)
	for {
		h, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			cleanup()
			return "", nil, err
		}
		name := filepath.Clean(filepath.FromSlash(h.Name))
		if strings.HasPrefix(name, "..") || filepath.IsAbs(name) {
			continue
		}
		p := filepath.Join(dir, name)
		switch h.Typeflag {
		case tar.TypeDir:
			os.MkdirAll(p, 0o755)
		case tar.TypeReg:
			os.MkdirAll(filepath.Dir(p), 0o755)
			f, err := os.Create(p)
			if err != nil {
				cleanup()
				return "", nil, err
			}
			_, err = io.Copy(f, tr)
			f.Close()
			if err != nil {
				cleanup()
				return "", nil, err
			}
		}
	}
	return dir, cleanup, nil
}

// findingKey は、基点と今の指摘を照らし合わせる鍵。行番号は動くので含めず、ファイルだけを使う。
func findingKey(f report.Finding) string {
	var files []string
	for _, t := range f.Trace {
		if i := strings.LastIndex(t, ":"); i >= 0 {
			if _, err := fmt.Sscanf(t[i+1:], "%d", new(int)); err == nil {
				t = t[:i]
			}
		}
		files = append(files, t)
	}
	return f.Law + "\x00" + f.Message + "\x00" + strings.Join(files, ",")
}

// Compare は、基点の結果と今の結果を、解消・新規・継続に分け、干渉の候補を求める（03 の「法則どうしの干渉」）。
func Compare(base, cur *report.Result) *report.Comparison {
	bk := map[string]report.Finding{}
	for _, f := range base.Findings {
		bk[findingKey(f)] = f
	}
	ck := map[string]bool{}
	c := &report.Comparison{Resolved: []report.Finding{}, New: []report.Finding{}, Continued: []report.Finding{}, Interference: []report.Interference{}}
	for _, f := range cur.Findings {
		k := findingKey(f)
		ck[k] = true
		if _, ok := bk[k]; ok {
			c.Continued = append(c.Continued, f)
		} else {
			c.New = append(c.New, f)
		}
	}
	for _, f := range base.Findings {
		if !ck[findingKey(f)] {
			c.Resolved = append(c.Resolved, f)
		}
	}
	// 解消した違反と、新たに生じた別の法則の違反が、同じ観測事実を根拠に含めば、干渉の候補とする。
	for _, r := range c.Resolved {
		facts := map[string]bool{}
		for _, id := range r.Facts {
			facts[id] = true
		}
		for _, n := range c.New {
			if n.Law == r.Law {
				continue
			}
			var shared []string
			for _, id := range n.Facts {
				if facts[id] {
					shared = append(shared, id)
				}
			}
			if len(shared) > 0 {
				sort.Strings(shared)
				c.Interference = append(c.Interference, report.Interference{Resolved: r.Law + "：" + r.Message, New: n.Law + "：" + n.Message, SharedFacts: shared})
			}
		}
	}
	return c
}

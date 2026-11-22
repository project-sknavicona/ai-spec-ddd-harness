package main

import (
	"flag"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

// migration は、ある種類の形式を、版 from から from+1 へ移す手順。
// 形式を変えるときは版を上げ、ここに手順を足す（02 の「形式の版」）。旧い版から順に当てていく。
type migration struct {
	kind  string
	from  string
	apply func(content string) (string, error)
}

// migrations は、移す手順の一覧。今の形式の版は 1 だけなので、まだ無い。
var migrations []migration

var reFormat = regexp.MustCompile(`(?m)^format:\s*sdh/([a-z-]+)@([0-9]+)\s*$`)

// cmdMigrate は sdh migrate：spec/ の YAML の形式を、この版の道具が読める版に移す。--dry-run なら書き換えない。
func cmdMigrate(args []string, stdout, stderr io.Writer) int {
	fs := flag.NewFlagSet("migrate", flag.ContinueOnError)
	fs.SetOutput(stderr)
	root := fs.String("root", ".", "リポジトリの根")
	dry := fs.Bool("dry-run", false, "書き換えずに、移すファイルを示すだけ")
	if err := fs.Parse(args); err != nil {
		return exitUsage
	}
	var files []string
	_ = filepath.WalkDir(filepath.Join(*root, "spec"), func(p string, d os.DirEntry, err error) error {
		if err == nil && !d.IsDir() && strings.HasSuffix(p, ".yaml") {
			files = append(files, p)
		}
		return nil
	})
	sort.Strings(files)
	moved, newer := 0, 0
	for _, p := range files {
		b, err := os.ReadFile(p)
		if err != nil {
			continue
		}
		content := string(b)
		rel, _ := filepath.Rel(*root, p)
		m := reFormat.FindStringSubmatch(content)
		if m == nil {
			continue
		}
		kind, ver := m[1], m[2]
		if ver == spec.FormatVersion {
			continue
		}
		if v, _ := strconv.Atoi(ver); v > mustAtoi(spec.FormatVersion) {
			fmt.Fprintf(stdout, "%s：形式 sdh/%s@%s は、この版の道具（%s）より新しい版です。道具を新しくしてください\n", filepath.ToSlash(rel), kind, ver, Version)
			newer++
			continue
		}
		changed := false
		for _, mg := range migrations {
			if mg.kind == kind && mg.from == ver {
				out, err := mg.apply(content)
				if err != nil {
					fmt.Fprintf(stderr, "%s：移せません: %v\n", filepath.ToSlash(rel), err)
					return exitFail
				}
				content, changed = out, true
			}
		}
		if !changed {
			fmt.Fprintf(stdout, "%s：形式 sdh/%s@%s を移す手順がありません\n", filepath.ToSlash(rel), kind, ver)
			newer++
			continue
		}
		moved++
		if *dry {
			fmt.Fprintf(stdout, "%s：移します\n", filepath.ToSlash(rel))
			continue
		}
		if err := os.WriteFile(p, []byte(content), 0o644); err != nil {
			fmt.Fprintln(stderr, err)
			return exitUsage
		}
		fmt.Fprintf(stdout, "%s：移しました\n", filepath.ToSlash(rel))
	}
	if moved == 0 && newer == 0 {
		fmt.Fprintln(stdout, "移すファイルはありません（すべて今の形式の版です）")
	}
	if newer > 0 {
		return exitFail
	}
	return exitOK
}

func mustAtoi(s string) int {
	n, _ := strconv.Atoi(s)
	return n
}

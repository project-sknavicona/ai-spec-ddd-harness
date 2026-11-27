package spec

import (
	"bytes"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
	"strings"

	"go.yaml.in/yaml/v3"
)

// Problem は、読み込みと形の検査で見つかった問題。法則が指摘に変える。
type Problem struct {
	Law     string // SPEC-SCHEMA / SPEC-ID / SPEC-RATIONALE
	File    string // リポジトリの根からの相対パス（/ 区切り）
	Line    int
	Message string
}

// Pos は、仕様の要素の位置。
type Pos struct {
	File string
	Line int
}

func (p Pos) String() string {
	if p.Line == 0 {
		return p.File
	}
	return fmt.Sprintf("%s:%d", p.File, p.Line)
}

// Doc は、読み込んだ 1 つのファイル。
type Doc[T any] struct {
	Path  string // リポジトリの根からの相対パス
	Bytes []byte
	Value T
}

// Spec は、spec/ 一式を読み込んだもの。
type Spec struct {
	Root string // リポジトリの根（spec/ の親）

	Harness      *Doc[Harness]
	Field        *Doc[Field]
	ContextMap   *Doc[ContextMap]
	Glossary     *Doc[Glossary]
	Models       []*Doc[Model]
	Flows        []*Doc[Flow]
	Features     []*Doc[Feature]
	Laws         *Doc[Laws]
	Polestars    *Doc[Polestars]
	Changes      []*Doc[Change]
	Observations []*Doc[Observation]

	// Unchecked は、形を定めていないので形の検査をしなかったファイル。
	Unchecked []string

	// IDPos は、ID を持つ要素の位置。ID が重複するときは最初のもの。
	IDPos map[string]Pos
	// idAll は、ID ごとのすべての位置（重複の検査に使う）。
	idAll map[string][]Pos
	// NamePos は、名前で呼ぶ要素（コンテキスト・集約・値オブジェクトなど）の位置。キーは「種類:名前」（最初に見つかったもの）と、
	// 「種類:名前@ファイル」（ファイルごと）。
	NamePos map[string]Pos
}

// ErrNoSpec は、spec/ が無いとき。
var ErrNoSpec = errors.New("spec/ がありません")

// Load は、root/spec を読み込む。形の問題は Problem として返し、読めないファイルがあっても続ける。
// 戻り値の error は、spec/ が無いなど、検査そのものができないときだけ。
func Load(root string) (*Spec, []Problem, error) {
	specDir := filepath.Join(root, "spec")
	if st, err := os.Stat(specDir); err != nil || !st.IsDir() {
		return nil, nil, ErrNoSpec
	}
	s := &Spec{
		Root:    root,
		IDPos:   map[string]Pos{},
		idAll:   map[string][]Pos{},
		NamePos: map[string]Pos{},
	}
	l := &loader{root: root, s: s}

	s.Harness = loadOne[Harness](l, "spec/harness.yaml", "harness", true)
	s.Field = loadOne[Field](l, "spec/field.yaml", "field", true)
	s.ContextMap = loadOne[ContextMap](l, "spec/strategic/context-map.yaml", "context-map", true)
	s.Glossary = loadOne[Glossary](l, "spec/strategic/glossary.yaml", "glossary", false)
	s.Laws = loadOne[Laws](l, "spec/laws.yaml", "laws", false)
	s.Polestars = loadOne[Polestars](l, "spec/polestars.yaml", "polestars", false)
	s.Models = loadMany[Model](l, "spec/contexts/*/model.yaml", "model")
	s.Flows = loadMany[Flow](l, "spec/flows/FLOW-*.yaml", "flow")
	s.Features = loadMany[Feature](l, "spec/features/FEAT-*.yaml", "feature")
	s.Changes = loadMany[Change](l, "spec/changes/CHG-*.yaml", "change")
	s.Observations = loadMany[Observation](l, "spec/observations/OBS-*.yaml", "observation")

	for _, name := range []string{"spec/strategic/quality.yaml", "spec/operations.yaml"} {
		if _, err := os.Stat(filepath.Join(root, filepath.FromSlash(name))); err == nil {
			s.Unchecked = append(s.Unchecked, name)
		}
	}

	l.checkUnknownFiles()
	return s, l.problems, nil
}

type loader struct {
	root     string
	s        *Spec
	problems []Problem
}

func (l *loader) add(law, file string, line int, format string, args ...any) {
	l.problems = append(l.problems, Problem{Law: law, File: file, Line: line, Message: fmt.Sprintf(format, args...)})
}

func loadOne[T any](l *loader, rel, kind string, required bool) *Doc[T] {
	abs := filepath.Join(l.root, filepath.FromSlash(rel))
	if _, err := os.Stat(abs); err != nil {
		if required {
			l.add("SPEC-SCHEMA", rel, 0, "%s がありません", rel)
		}
		return nil
	}
	return loadFile[T](l, rel, kind)
}

func loadMany[T any](l *loader, pattern, kind string) []*Doc[T] {
	matches, _ := filepath.Glob(filepath.Join(l.root, filepath.FromSlash(pattern)))
	sort.Strings(matches)
	var out []*Doc[T]
	for _, abs := range matches {
		rel, _ := filepath.Rel(l.root, abs)
		if d := loadFile[T](l, filepath.ToSlash(rel), kind); d != nil {
			out = append(out, d)
		}
	}
	return out
}

func loadFile[T any](l *loader, rel, kind string) *Doc[T] {
	b, err := os.ReadFile(filepath.Join(l.root, filepath.FromSlash(rel)))
	if err != nil {
		l.add("SPEC-SCHEMA", rel, 0, "読めません：%v", err)
		return nil
	}
	var root yaml.Node
	if err := yaml.Unmarshal(b, &root); err != nil {
		l.add("SPEC-SCHEMA", rel, 0, "YAML として読めません：%v", err)
		return nil
	}
	if len(root.Content) == 0 {
		l.add("SPEC-SCHEMA", rel, 0, "中身が空です")
		return nil
	}
	top := root.Content[0]

	w := &walker{l: l, file: rel}
	var zero T
	w.walk(top, typeOf(zero), "")
	w.checkFormat(top, kind)

	var v T
	dec := yaml.NewDecoder(bytes.NewReader(b))
	if err := dec.Decode(&v); err != nil {
		var te *yaml.TypeError
		if errors.As(err, &te) {
			for _, e := range te.Errors {
				l.add("SPEC-SCHEMA", rel, lineOfYAMLError(e), "値の型が違います：%s", e)
			}
		} else {
			l.add("SPEC-SCHEMA", rel, 0, "読めません：%v", err)
		}
	}
	return &Doc[T]{Path: rel, Bytes: b, Value: v}
}

// lineOfYAMLError は "line 12: …" の形のメッセージから行を取り出す。
func lineOfYAMLError(msg string) int {
	var n int
	if _, err := fmt.Sscanf(msg, "line %d:", &n); err == nil {
		return n
	}
	return 0
}

// checkUnknownFiles は、spec/ の中の、形を知らない YAML を SPEC-SCHEMA にする。
// 決まった置き場所以外に YAML を置くと、検査されないまま残るため。
func (l *loader) checkUnknownFiles() {
	known := []string{
		"spec/harness.yaml", "spec/field.yaml",
		"spec/strategic/context-map.yaml", "spec/strategic/glossary.yaml", "spec/strategic/quality.yaml",
		"spec/contexts/*/model.yaml", "spec/flows/FLOW-*.yaml", "spec/features/FEAT-*.yaml",
		"spec/laws.yaml", "spec/polestars.yaml", "spec/operations.yaml",
		"spec/observations/OBS-*.yaml", "spec/changes/CHG-*.yaml",
		"spec/acceptances.yaml", "spec/examinations/*.yaml", "spec/approvals/*.yaml",
	}
	var unknown []string
	_ = filepath.WalkDir(filepath.Join(l.root, "spec"), func(p string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return nil
		}
		if !strings.HasSuffix(p, ".yaml") && !strings.HasSuffix(p, ".yml") {
			return nil
		}
		rel, _ := filepath.Rel(l.root, p)
		rel = filepath.ToSlash(rel)
		for _, k := range known {
			if ok, _ := filepath.Match(k, rel); ok {
				return nil
			}
		}
		unknown = append(unknown, rel)
		return nil
	})
	sort.Strings(unknown)
	for _, u := range unknown {
		l.add("SPEC-SCHEMA", u, 0, "決まった置き場所でない YAML です。検査されません（置き場所は 02 の「ファイルの置き方」）")
	}
}

// AllIDs は、ID ごとのすべての位置を返す（重複の検査用）。
func (s *Spec) AllIDs() map[string][]Pos { return s.idAll }

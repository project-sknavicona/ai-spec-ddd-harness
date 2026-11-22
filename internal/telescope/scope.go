// Package telescope は望遠鏡（道具に組み込んだ、コードを機械で読む読み取り器）の共通部分を持つ（03 の「望遠鏡が読む言語」）。
package telescope

import (
	"crypto/sha256"
	"encoding/hex"
	"io/fs"
	"path"
	"path/filepath"
	"sort"
	"strings"

	"github.com/project-sknavicona/ai-spec-ddd-harness/internal/spec"
)

// Match は、/ 区切りのパスがパターンに当てはまるかを見る。
// パターンの ** は 0 個以上のフォルダーに、それ以外は path.Match の決まり（* ・? ・[…]）に当てはまる。
func Match(pattern, p string) bool {
	return matchSegs(strings.Split(pattern, "/"), strings.Split(p, "/"))
}

func matchSegs(ps, ss []string) bool {
	for len(ps) > 0 {
		if ps[0] == "**" {
			if len(ps) == 1 {
				return true
			}
			for i := 0; i <= len(ss); i++ {
				if matchSegs(ps[1:], ss[i:]) {
					return true
				}
			}
			return false
		}
		if len(ss) == 0 {
			return false
		}
		if ok, _ := path.Match(ps[0], ss[0]); !ok {
			return false
		}
		ps, ss = ps[1:], ss[1:]
	}
	return len(ss) == 0
}

// Place は、コードの場所が属するコンテキストと層。
type Place struct {
	Context string
	Layer   string
}

// Scope は、視野に入るコードの一覧と、場所とコンテキストの対応。
type Scope struct {
	Root     string
	Files    []string // 視野に入るファイル（根からの相対パス、/ 区切り、並べ替え済み）
	contexts []spec.CodeContext
}

// NewScope は、field.yaml の code の include・exclude から、視野に入るファイルを集める。
func NewScope(root string, code *spec.FieldCode) *Scope {
	s := &Scope{Root: root}
	if code == nil {
		return s
	}
	s.contexts = code.Contexts
	_ = filepath.WalkDir(root, func(p string, d fs.DirEntry, err error) error {
		if err != nil {
			return nil
		}
		rel, _ := filepath.Rel(root, p)
		rel = filepath.ToSlash(rel)
		if d.IsDir() {
			if rel != "." && (strings.HasPrefix(d.Name(), ".") || rel == "spec") {
				return filepath.SkipDir
			}
			return nil
		}
		if !anyMatch(code.Include, rel) || anyMatch(code.Exclude, rel) {
			return nil
		}
		s.Files = append(s.Files, rel)
		return nil
	})
	sort.Strings(s.Files)
	return s
}

func anyMatch(patterns []string, p string) bool {
	for _, pat := range patterns {
		if Match(pat, p) {
			return true
		}
	}
	return false
}

// PlaceOf は、ファイルが属するコンテキストと層を返す。field.yaml の code.contexts の最初に当てはまったもの。
func (s *Scope) PlaceOf(file string) (Place, bool) {
	for _, c := range s.contexts {
		if Match(c.Match, file) {
			return Place{Context: c.Context, Layer: c.Layer}, true
		}
	}
	return Place{}, false
}

// Digest は、ファイルの中身の指紋。
func Digest(b []byte) string {
	sum := sha256.Sum256(b)
	return "sha256:" + hex.EncodeToString(sum[:])
}

// Unread は、望遠鏡が読まなかった（読めなかった）範囲。未観測として出す。
type Unread struct {
	What   string
	Reason string
}

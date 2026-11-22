package signoff

import (
	"fmt"
	"strings"
)

// Diff は、2 つの文章の行の差分を、unified diff に近い形で返す（変わった行と、前後 2 行）。
// 仕様のファイルは小さいので、単純な最長共通部分列で求める。
func Diff(oldText, newText string) (string, int, int) {
	a, b := strings.Split(oldText, "\n"), strings.Split(newText, "\n")
	n, m := len(a), len(b)
	lcs := make([][]int, n+1)
	for i := range lcs {
		lcs[i] = make([]int, m+1)
	}
	for i := n - 1; i >= 0; i-- {
		for j := m - 1; j >= 0; j-- {
			if a[i] == b[j] {
				lcs[i][j] = lcs[i+1][j+1] + 1
			} else if lcs[i+1][j] >= lcs[i][j+1] {
				lcs[i][j] = lcs[i+1][j]
			} else {
				lcs[i][j] = lcs[i][j+1]
			}
		}
	}
	type op struct {
		kind byte
		text string
		line int
	}
	var ops []op
	i, j := 0, 0
	for i < n || j < m {
		switch {
		case i < n && j < m && a[i] == b[j]:
			ops = append(ops, op{' ', a[i], j + 1})
			i++
			j++
		case j < m && (i == n || lcs[i][j+1] >= lcs[i+1][j]):
			ops = append(ops, op{'+', b[j], j + 1})
			j++
		default:
			ops = append(ops, op{'-', a[i], j + 1})
			i++
		}
	}
	var sb strings.Builder
	added, removed := 0, 0
	show := make([]bool, len(ops))
	for k, o := range ops {
		if o.kind != ' ' {
			for d := -2; d <= 2; d++ {
				if k+d >= 0 && k+d < len(ops) {
					show[k+d] = true
				}
			}
			if o.kind == '+' {
				added++
			} else {
				removed++
			}
		}
	}
	prev := -2
	for k, o := range ops {
		if !show[k] {
			continue
		}
		if k != prev+1 {
			fmt.Fprintf(&sb, "@@ %d 行目あたり @@\n", o.line)
		}
		fmt.Fprintf(&sb, "%c %s\n", o.kind, o.text)
		prev = k
	}
	return sb.String(), added, removed
}

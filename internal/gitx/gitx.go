// Package gitx は、git の実行ファイルを呼ぶ小さな補助。git が無い環境では、呼び出し元が「確かめられない」と扱う。
package gitx

import (
	"bytes"
	"os/exec"
	"strings"
)

// Run は、root で git を実行し、標準出力を返す。
func Run(root string, args ...string) (string, error) {
	cmd := exec.Command("git", append([]string{"-C", root}, args...)...)
	var out, errb bytes.Buffer
	cmd.Stdout, cmd.Stderr = &out, &errb
	if err := cmd.Run(); err != nil {
		return "", err
	}
	return strings.TrimRight(out.String(), "\n"), nil
}

// UserEmail は、git の設定の user.email。
func UserEmail(root string) string {
	s, _ := Run(root, "config", "user.email")
	return strings.TrimSpace(s)
}

// LastAuthor は、ファイルを最後に変えたコミットの作者のメールアドレス。
func LastAuthor(root, file string) string {
	s, _ := Run(root, "log", "-1", "--format=%ae", "--", file)
	return strings.TrimSpace(s)
}

// Dirty は、ファイルに、コミットしていない変更があるか。
func Dirty(root, file string) bool {
	s, err := Run(root, "status", "--porcelain", "--", file)
	return err == nil && strings.TrimSpace(s) != ""
}

// Head は、今のコミットの ID。
func Head(root string) string {
	s, _ := Run(root, "rev-parse", "HEAD")
	return strings.TrimSpace(s)
}

// Show は、ブロブ ID の中身を git から取り出す。
func Show(root, blob string) (string, bool) {
	s, err := Run(root, "cat-file", "-p", blob)
	return s, err == nil
}

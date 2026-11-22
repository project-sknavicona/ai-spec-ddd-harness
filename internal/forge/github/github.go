// Package github は、ホスティング（GitHub・GitHub Actions）に固有の処理を 1 か所にまとめる（04 の「CI とホスティング」）。
// ほかのホスティングへ移すときは、これに相当するパッケージを足す。道具の判定は、ここに書かない。
// ネットワークには出ない。GitHub Actions が渡す環境変数とイベントのファイルだけを読む。
package github

import (
	"encoding/json"
	"fmt"
	"io"
	"os"
	"strings"
)

// Detected は、GitHub Actions の中で動いているか。
func Detected() bool { return os.Getenv("GITHUB_ACTIONS") == "true" }

// Range は、このイベントで確かめるコミットの範囲（基点と先端）を返す。
// push は before..after、pull_request は base..head。基点が無い（新しい枝の最初の push）ときは base を空で返す。
func Range() (base, head string, err error) {
	path := os.Getenv("GITHUB_EVENT_PATH")
	if path == "" {
		return "", "", fmt.Errorf("GITHUB_EVENT_PATH がありません")
	}
	b, err := os.ReadFile(path)
	if err != nil {
		return "", "", err
	}
	var ev struct {
		Before      string `json:"before"`
		After       string `json:"after"`
		PullRequest *struct {
			Base struct {
				SHA string `json:"sha"`
			} `json:"base"`
			Head struct {
				SHA string `json:"sha"`
			} `json:"head"`
		} `json:"pull_request"`
	}
	if err := json.Unmarshal(b, &ev); err != nil {
		return "", "", fmt.Errorf("イベントのファイルを読めません: %v", err)
	}
	if ev.PullRequest != nil {
		return ev.PullRequest.Base.SHA, ev.PullRequest.Head.SHA, nil
	}
	if strings.Trim(ev.Before, "0") == "" {
		return "", ev.After, nil
	}
	return ev.Before, ev.After, nil
}

// Annotate は、GitHub Actions の注記（画面のファイルの行に出るエラー）を出す。
func Annotate(w io.Writer, level, file string, line int, msg string) {
	msg = strings.NewReplacer("%", "%25", "\r", "%0D", "\n", "%0A").Replace(msg)
	if file == "" {
		fmt.Fprintf(w, "::%s::%s\n", level, msg)
		return
	}
	if line > 0 {
		fmt.Fprintf(w, "::%s file=%s,line=%d::%s\n", level, file, line, msg)
		return
	}
	fmt.Fprintf(w, "::%s file=%s::%s\n", level, file, msg)
}

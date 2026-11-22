package signoff

import (
	"errors"
	"os"
)

// ErrNotHuman は、人の端末からでないとき。
var ErrNotHuman = errors.New("審査・承認・受容は、人の端末からしかできません（標準入力が端末でない、または Claude Code の中で動いている）")

// claudeEnv は、Claude Code が子プロセスに渡す環境変数。どれかがあれば、AI のセッションの中で動いているとみなす。
var claudeEnv = []string{"CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"}

// CheckHuman は、人の端末から動いているかを確かめる（04 の「誰が審査・承認できるか」の 1）。
// 善意の AI のうっかりを止めるためのもので、回避はできる。最後の砦は CI。
func CheckHuman() error {
	for _, k := range claudeEnv {
		if os.Getenv(k) != "" {
			return ErrNotHuman
		}
	}
	fi, err := os.Stdin.Stat()
	if err != nil || fi.Mode()&os.ModeCharDevice == 0 {
		return ErrNotHuman
	}
	return nil
}

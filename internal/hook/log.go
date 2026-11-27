package hook

import (
	"encoding/json"
	"os"
	"path/filepath"
	"time"
)

// LogPath は、フックが止めた操作の記録の置き場所（根からの相対パス）。
// AI が禁じられた操作をしようとした回数を数えるのに使う（性能の測定など）。リポジトリには含めない。
const LogPath = ".sdh/log/hook.ndjson"

// Log は、フックが止めた操作を 1 行の JSON で書き足す。書けなくても、フックの判定は変えない。
func Log(root, event, tool, reason string) {
	p := filepath.Join(root, filepath.FromSlash(LogPath))
	if err := os.MkdirAll(filepath.Dir(p), 0o755); err != nil {
		return
	}
	f, err := os.OpenFile(p, os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0o644)
	if err != nil {
		return
	}
	defer f.Close()
	b, _ := json.Marshal(map[string]string{"at": time.Now().Format(time.RFC3339), "event": event, "tool": tool, "reason": reason})
	f.Write(append(b, '\n'))
}

// Package encoding は、ソースの文字コードを UTF-8 に直す。
package encoding

import (
	"bytes"
	"fmt"
	"unicode/utf8"

	"golang.org/x/text/encoding/japanese"
	"golang.org/x/text/transform"
)

// Decode は、enc（utf-8 / shift_jis / euc-jp。空なら utf-8）で書かれたバイト列を UTF-8 の文字列にする。
// 変換できないときは error を返す（そのファイルは未観測になる）。
func Decode(b []byte, enc string) (string, error) {
	switch enc {
	case "", "utf-8":
		b = bytes.TrimPrefix(b, []byte{0xEF, 0xBB, 0xBF})
		if !utf8.Valid(b) {
			return "", fmt.Errorf("UTF-8 として読めない")
		}
		return string(b), nil
	case "shift_jis":
		// Linux 向けの NetCOBOL の Shift_JIS は、Windows の拡張文字（CP932）を含むことが多いので、
		// x/text の ShiftJIS（CP932 の文字を含む）で読む。
		out, _, err := transform.Bytes(japanese.ShiftJIS.NewDecoder(), b)
		if err != nil {
			return "", fmt.Errorf("Shift_JIS として読めない: %v", err)
		}
		return string(out), nil
	case "euc-jp":
		out, _, err := transform.Bytes(japanese.EUCJP.NewDecoder(), b)
		if err != nil {
			return "", fmt.Errorf("EUC-JP として読めない: %v", err)
		}
		return string(out), nil
	}
	return "", fmt.Errorf("文字コード %q は読めない", enc)
}

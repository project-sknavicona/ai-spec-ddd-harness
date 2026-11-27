// Package acceptance は、受け入れの確認のための入口。DB を開いて API をつなぐだけで、業務の規則は持たない。
package acceptance

import (
	"net/http"

	"example.com/readinglog/internal/readinglog/infrastructure"
)

// NewHandler は、SQLite のファイル dbPath を使う API の http.Handler を返す。表が無ければ作る。
func NewHandler(dbPath string) (http.Handler, error) {
	db, err := infrastructure.OpenDB(dbPath)
	if err != nil {
		return nil, err
	}
	return infrastructure.NewHandler(db), nil
}

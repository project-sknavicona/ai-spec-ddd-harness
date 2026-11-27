// 読書記録のサーバーの起動。設定を読んで API を動かすだけで、業務の規則は持たない。
package main

import (
	"log"
	"net/http"
	"os"

	"example.com/readinglog/acceptance"
)

func main() {
	dbPath := env("READINGLOG_DB", "readinglog.db")
	addr := env("READINGLOG_ADDR", ":8080")
	h, err := acceptance.NewHandler(dbPath)
	if err != nil {
		log.Fatal(err)
	}
	log.Printf("読書記録の API を %s で起動します（DB：%s）", addr, dbPath)
	log.Fatal(http.ListenAndServe(addr, h))
}

func env(key, def string) string {
	if v := os.Getenv(key); v != "" {
		return v
	}
	return def
}

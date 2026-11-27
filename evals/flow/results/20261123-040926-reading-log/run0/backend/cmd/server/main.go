// 読書履歴の API サーバー。frontend の開発サーバー（Vite）は、/api をここへ中継する。
package main

import (
	"flag"
	"log"
	"net/http"

	"example.com/readinglog/acceptance"
)

func main() {
	addr := flag.String("addr", ":8080", "待ち受けるアドレス")
	db := flag.String("db", "readinglog.db", "SQLite のファイル")
	flag.Parse()
	h, err := acceptance.NewHandler(*db)
	if err != nil {
		log.Fatal(err)
	}
	log.Printf("待ち受け中: %s（データベース: %s）", *addr, *db)
	log.Fatal(http.ListenAndServe(*addr, h))
}

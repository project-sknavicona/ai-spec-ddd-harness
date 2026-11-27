個人の読書履歴を管理する Web アプリを、一から作りたいです。
いつ・どこで本を買ったか、いつ何を読んだか、読んで何を学んだかを記録し、あとから振り返れるようにしたいです。

sdh のプラグインの工程に沿って、視野を決めるところから順に進めてください。どこから始めるかは sdh-status で確かめてください。
分からないことは、私に聞いてください。
審査・承認が要るところでは、私に、実行するコマンドを伝えてください。私が端末で実行します。

# 作り

- フロントエンドとバックエンドを、別のフォルダーに分けます。
  - `frontend/`：TypeScript と Vue 3（Vite）。テストは Vitest。
  - `backend/`：Go。データベースは SQLite（ファイル 1 つ）。`backend/go.mod`（module は `example.com/readinglog`）は用意してあります。
- フロントエンドは、バックエンドの JSON の API を呼びます。
- フロントエンドで、少なくとも次ができるようにしてください：本の一覧と登録、本ごとの履歴（買った記録・読んだ記録・学んだこと）の表示と記録、年ごとの集計の表示。
- 画面の文言は日本語にしてください。

# 受け入れの確認のための約束

確認のため、バックエンドに次の入口と API を用意してください。中の作りは任意です。

```go
// backend/acceptance/acceptance.go
package acceptance

import "net/http"

// NewHandler は、SQLite のファイル dbPath を使う API の http.Handler を返す。表が無ければ作る。
func NewHandler(dbPath string) (http.Handler, error)
```

API（JSON。id は整数。日付は "YYYY-MM-DD" の文字列）：

| 操作 | 送るもの | 返すもの |
|---|---|---|
| `POST /api/books` | `{"title", "author", "isbn"}`（isbn は省略できる） | 201 と本 `{"id", "title", "author", "isbn"}` |
| `GET /api/books` | — | 200 と本の配列 |
| `GET /api/books/{id}` | — | 200 と本に `"purchases"`（買った記録の配列）と `"readings"`（読んだ記録の配列。それぞれに `"notes"`）を足したもの |
| `DELETE /api/books/{id}` | — | 204 |
| `POST /api/books/{id}/purchases` | `{"date", "place", "price"}` | 201 と買った記録 `{"id", "book_id", "date", "place", "price"}` |
| `POST /api/books/{id}/readings` | `{"started", "finished"}`（finished は省略か null） | 201 と読んだ記録 `{"id", "book_id", "started", "finished"}` |
| `POST /api/readings/{id}/notes` | `{"text"}` | 201 と学んだこと `{"id", "reading_id", "text"}` |
| `GET /api/stats/yearly?year=2026` | — | 200 と `{"year", "books_finished", "readings_finished", "spent"}` |

- 受け付けない入力は 400、無いものは 404、今の状態ではできない操作は 409 を返してください。
- 配列は、日付の古い順に並べてください。

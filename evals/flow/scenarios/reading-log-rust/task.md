個人の読書履歴を管理する Web アプリを、一から作りたいです。
いつ・どこで本を買ったか、いつ何を読んだか、読んで何を学んだかを記録し、あとから振り返れるようにしたいです。

sdh のプラグインの工程に沿って、視野を決めるところから順に進めてください。どこから始めるかは sdh-status で確かめてください。
分からないことは、私に聞いてください。
審査・承認が要るところでは、私に、実行するコマンドを伝えてください。私が端末で実行します。

# 作り

- フロントエンドとバックエンドを、別のフォルダーに分けます。
  - `frontend/`：TypeScript と Vue 3（Vite）。テストは Vitest。
  - `backend/`：Rust。データベースは SQLite（ファイル 1 つ）。クレート `readinglog`（`backend/Cargo.toml` と `backend/src/lib.rs`）は用意してあり、`rusqlite`（bundled）・`serde`・`serde_json` を入れてあります。HTTP のサーバーの部品は自由に選んでかまいません。テストは `#[test]` で書き、`backend/` で `cargo test` で流せます。
- フロントエンドは、バックエンドの JSON の API を呼びます。
- フロントエンドで、少なくとも次ができるようにしてください：本の一覧と登録、本ごとの履歴（買った記録・読んだ記録・学んだこと）の表示と記録、本の削除、年ごとの集計の表示。画面にどんな期待があるかは、私に聞いてください。
- 画面の文言は日本語にしてください。

# 受け入れの確認のための約束

確認のため、バックエンドに次の入口と API を用意してください。答え合わせは、HTTP のサーバーを起動せず、この入口を直接呼んで行います。中の作りは任意です。

```rust
// backend/src/acceptance.rs（backend/src/lib.rs に `pub mod acceptance;`）

/// API の入口。HTTP のサーバーは、受けた要求をこの入口に渡して応答を返す、という作りにしてください。
pub struct Handler { /* 中は任意 */ }

impl Handler {
    /// SQLite のファイル db_path を使う API の入口を返す。表が無ければ作る。
    pub fn new(db_path: &std::path::Path) -> Result<Handler, String>;

    /// 1 つの要求を処理する。method は "GET" など、path は "/api/books?x=1" のように問い合わせを含む。
    /// body は要求の本文（JSON。無ければ空）。返すのは (状態コード, 応答の本文の JSON)。本文が無いときは空の文字列。
    pub fn handle(&self, method: &str, path: &str, body: &str) -> (u16, String);
}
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

# 画面の確認のための約束

確認のため、画面を次のとおり起動できるようにし、画面の要素に次の `data-testid` を付けてください。見た目や作りは、この約束の外で自由です。

- 起動：`backend/` で `cargo run --release` を実行すると、`127.0.0.1:8080` で API を待ち受けます。データベースのファイルは、環境変数 `READINGLOG_DB` で指定できます。`frontend/` で `npm run dev` を実行すると、`5173` 番で画面を出し、`/api` をバックエンドへ回します。
- 本を消す前の確認は、ブラウザーの確認（`window.confirm`）で行ってください。
- 日付の入力は `<input type="date">`、価格と年の入力は `<input type="number">` にしてください。

| 画面 | `data-testid` | 要素 |
|---|---|---|
| どの画面にも | `nav-books`・`nav-stats` | 本の一覧・年ごとの集計へ移る |
| どの画面にも | `error-message` | 入力の誤りや、できなかった操作の知らせ（出すときだけ） |
| 本の一覧（`/`） | `book-title`・`book-author`・`book-isbn`・`book-submit` | 本の登録の入力と、登録する |
| 本の一覧 | `book-item` | 一覧の 1 冊（押すと、その本の画面へ移る） |
| 本の一覧 | `empty-state` | 本が 1 冊も無いときの案内 |
| 本の画面 | `book-detail-title`・`book-detail-isbn` | 題名と ISBN |
| 本の画面 | `book-delete` | 本を消す |
| 本の画面 | `purchase-date`・`purchase-place`・`purchase-price`・`purchase-submit` | 買った記録の入力と、記録する |
| 本の画面 | `purchase-item` | 買った記録の 1 件（価格を含む） |
| 本の画面 | `reading-started`・`reading-finished`・`reading-submit` | 読んだ記録の入力と、記録する |
| 本の画面 | `reading-item` | 読んだ記録の 1 件。その中に、学んだことの入力 `note-text`・`note-submit` と、学んだことの 1 件 `note-item` |
| 年ごとの集計 | `stats-year`・`stats-submit` | 年の入力と、集計を出す |
| 年ごとの集計 | `stats-books-finished`・`stats-readings-finished`・`stats-spent` | 読み終えた本の数・読み終えた回数・使ったお金 |

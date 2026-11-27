package infrastructure

import (
	"database/sql"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"
)

type testEnv struct {
	t  *testing.T
	h  http.Handler
	db *sql.DB
}

func newTestEnv(t *testing.T) *testEnv {
	t.Helper()
	db, err := OpenDB(filepath.Join(t.TempDir(), "test.db"))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { db.Close() })
	return &testEnv{t: t, h: NewHandler(db), db: db}
}

func (e *testEnv) do(method, path, body string) (int, []byte) {
	e.t.Helper()
	var req *http.Request
	if body == "" {
		req = httptest.NewRequest(method, path, nil)
	} else {
		req = httptest.NewRequest(method, path, strings.NewReader(body))
		req.Header.Set("Content-Type", "application/json")
	}
	rec := httptest.NewRecorder()
	e.h.ServeHTTP(rec, req)
	return rec.Code, rec.Body.Bytes()
}

func (e *testEnv) postBook(title, author, isbn string) (int, map[string]any) {
	e.t.Helper()
	b := map[string]any{"title": title, "author": author}
	if isbn != "" {
		b["isbn"] = isbn
	}
	raw, _ := json.Marshal(b)
	code, body := e.do("POST", "/api/books", string(raw))
	var m map[string]any
	_ = json.Unmarshal(body, &m)
	return code, m
}

func (e *testEnv) mustBook(title, author, isbn string) int64 {
	e.t.Helper()
	code, m := e.postBook(title, author, isbn)
	if code != 201 {
		e.t.Fatalf("本の登録が 201 でない: %d %v", code, m)
	}
	return int64(m["id"].(float64))
}

func (e *testEnv) listBooks() []map[string]any {
	e.t.Helper()
	code, body := e.do("GET", "/api/books", "")
	if code != 200 {
		e.t.Fatalf("一覧が 200 でない: %d", code)
	}
	var arr []map[string]any
	if err := json.Unmarshal(body, &arr); err != nil {
		e.t.Fatal(err)
	}
	return arr
}

func errorCode(body []byte) string {
	var m map[string]any
	_ = json.Unmarshal(body, &m)
	s, _ := m["error"].(string)
	return s
}

func (e *testEnv) exec(q string, args ...any) {
	e.t.Helper()
	if _, err := e.db.Exec(q, args...); err != nil {
		e.t.Fatal(err)
	}
}

func (e *testEnv) expectRejected(title, author, isbn, wantErr string) {
	e.t.Helper()
	before := len(e.listBooks())
	b := map[string]any{"title": title, "author": author}
	if isbn != "" {
		b["isbn"] = isbn
	}
	raw, _ := json.Marshal(b)
	code, body := e.do("POST", "/api/books", string(raw))
	if code != 400 {
		e.t.Errorf("title=%q author=%q isbn=%q: 400 のはずが %d", title, author, isbn, code)
	}
	if got := errorCode(body); got != wantErr {
		e.t.Errorf("title=%q author=%q isbn=%q: error は %q のはずが %q", title, author, isbn, wantErr, got)
	}
	if after := len(e.listBooks()); after != before {
		e.t.Errorf("本が増えた: %d -> %d", before, after)
	}
}

// AC-0001-01
func TestAC_0001_01_ISBNなしで登録できる(t *testing.T) {
	e := newTestEnv(t)
	code, m := e.postBook("吾輩は猫である", "夏目漱石", "")
	if code != 201 {
		t.Fatalf("201 のはずが %d", code)
	}
	if _, ok := m["id"].(float64); !ok {
		t.Errorf("id が整数でない: %v", m["id"])
	}
	if m["title"] != "吾輩は猫である" || m["author"] != "夏目漱石" {
		t.Errorf("題名・著者が違う: %v", m)
	}
	if isbn, ok := m["isbn"].(string); !ok || isbn != "" {
		t.Errorf("isbn は空の文字列のはず: %#v", m["isbn"])
	}
}

// AC-0001-02
func TestAC_0001_02_ISBN13はハイフンを除いて返る(t *testing.T) {
	e := newTestEnv(t)
	code, m := e.postBook("坊っちゃん", "夏目漱石", "978-4-10-101001-4")
	if code != 201 || m["isbn"] != "9784101010014" {
		t.Errorf("code=%d isbn=%v", code, m["isbn"])
	}
}

// AC-0001-03
func TestAC_0001_03_ISBN10は13桁にして持つ(t *testing.T) {
	e := newTestEnv(t)
	code, m := e.postBook("坊っちゃん", "夏目漱石", "4-10-101001-3")
	if code != 201 || m["isbn"] != "9784101010014" {
		t.Errorf("code=%d isbn=%v", code, m["isbn"])
	}
}

// AC-0001-04
func TestAC_0001_04_空白区切りのISBN(t *testing.T) {
	e := newTestEnv(t)
	code, m := e.postBook("坊っちゃん", "夏目漱石", "978 4 10 101001 4")
	if code != 201 || m["isbn"] != "9784101010014" {
		t.Errorf("code=%d isbn=%v", code, m["isbn"])
	}
}

// AC-0001-05
func TestAC_0001_05_検査桁Xの_ISBN10(t *testing.T) {
	e := newTestEnv(t)
	code, m := e.postBook("X の本", "著者", "0-8044-2957-X")
	if code != 201 || m["isbn"] != "9780804429573" {
		t.Errorf("code=%d isbn=%v", code, m["isbn"])
	}
}

// AC-0001-06
func TestAC_0001_06_ISBNなしは重複を調べない(t *testing.T) {
	e := newTestEnv(t)
	e.mustBook("吾輩は猫である", "夏目漱石", "")
	e.mustBook("吾輩は猫である", "夏目漱石", "")
	if n := len(e.listBooks()); n != 2 {
		t.Errorf("本は 2 冊のはずが %d", n)
	}
}

// AC-0001-07
func TestAC_0001_07_ISBNの空文字とnullはISBNなし(t *testing.T) {
	e := newTestEnv(t)
	for _, body := range []string{
		`{"title":"A","author":"B","isbn":""}`,
		`{"title":"A","author":"B","isbn":null}`,
	} {
		code, raw := e.do("POST", "/api/books", body)
		var m map[string]any
		_ = json.Unmarshal(raw, &m)
		if code != 201 || m["isbn"] != "" {
			t.Errorf("body=%s code=%d isbn=%#v", body, code, m["isbn"])
		}
	}
}

// AC-0001-08
func TestAC_0001_08_一覧は登録の古い順(t *testing.T) {
	e := newTestEnv(t)
	// 題名の並びと逆の順に登録して、題名ではなく登録の順で返ることを確かめる
	c := e.mustBook("C", "著者", "")
	a := e.mustBook("A", "著者", "")
	b := e.mustBook("B", "著者", "")
	arr := e.listBooks()
	if len(arr) != 3 {
		t.Fatalf("3 冊のはずが %d", len(arr))
	}
	for i, want := range []struct {
		id    int64
		title string
	}{{c, "C"}, {a, "A"}, {b, "B"}} {
		if int64(arr[i]["id"].(float64)) != want.id || arr[i]["title"] != want.title {
			t.Errorf("%d 番目は %s のはず: %v", i, want.title, arr[i])
		}
	}
}

// AC-0001-09
func TestAC_0001_09_一覧が空なら空の配列(t *testing.T) {
	e := newTestEnv(t)
	code, body := e.do("GET", "/api/books", "")
	if code != 200 || strings.TrimSpace(string(body)) != "[]" {
		t.Errorf("code=%d body=%s", code, body)
	}
}

// AC-0001-10
func TestAC_0001_10_記録の無い本は削除できる(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	code, _ := e.do("DELETE", "/api/books/"+itoa(id), "")
	if code != 204 {
		t.Fatalf("204 のはずが %d", code)
	}
	if n := len(e.listBooks()); n != 0 {
		t.Errorf("本が残っている: %d", n)
	}
}

// AC-0001-11
func TestAC_0001_11_買った記録のある本は削除できない(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.exec(`INSERT INTO purchases(book_id, date, place, price) VALUES(?, '2026-03-05', '書店', 1200)`, id)
	code, body := e.do("DELETE", "/api/books/"+itoa(id), "")
	if code != 409 || errorCode(body) != "conflict" {
		t.Errorf("code=%d body=%s", code, body)
	}
	if n := len(e.listBooks()); n != 1 {
		t.Errorf("本は残るはずが %d", n)
	}
	var n int
	e.db.QueryRow(`SELECT COUNT(*) FROM purchases`).Scan(&n)
	if n != 1 {
		t.Errorf("買った記録は残るはずが %d", n)
	}
}

// AC-0001-12
func TestAC_0001_12_読んだ記録のある本は削除できない(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.exec(`INSERT INTO readings(book_id, started, finished) VALUES(?, '2026-04-01', NULL)`, id)
	code, body := e.do("DELETE", "/api/books/"+itoa(id), "")
	if code != 409 || errorCode(body) != "conflict" {
		t.Errorf("code=%d body=%s", code, body)
	}
	if n := len(e.listBooks()); n != 1 {
		t.Errorf("本は残るはずが %d", n)
	}
	var n int
	e.db.QueryRow(`SELECT COUNT(*) FROM readings`).Scan(&n)
	if n != 1 {
		t.Errorf("読んだ記録は残るはずが %d", n)
	}
}

// AC-0001-13
func TestAC_0001_13_無い本の削除は404(t *testing.T) {
	e := newTestEnv(t)
	code, body := e.do("DELETE", "/api/books/999", "")
	if code != 404 || errorCode(body) != "not_found" {
		t.Errorf("code=%d body=%s", code, body)
	}
}

// AC-0001-14
func TestAC_0001_14_無い本と整数でないidの詳細は404(t *testing.T) {
	e := newTestEnv(t)
	for _, p := range []string{"/api/books/999", "/api/books/abc"} {
		code, body := e.do("GET", p, "")
		if code != 404 || errorCode(body) != "not_found" {
			t.Errorf("%s: code=%d body=%s", p, code, body)
		}
	}
}

// AC-0001-15
func TestAC_0001_15_詳細は買った記録と読んだ記録を足して返す(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("坊っちゃん", "夏目漱石", "978-4-10-101001-4")
	e.exec(`INSERT INTO purchases(book_id, date, place, price) VALUES(?, '2026-03-05', '神保町', 1200)`, id)
	e.exec(`INSERT INTO readings(book_id, started, finished) VALUES(?, '2026-04-01', '2026-04-10')`, id)
	e.exec(`INSERT INTO notes(reading_id, text) VALUES(1, '学んだこと')`)
	code, body := e.do("GET", "/api/books/"+itoa(id), "")
	if code != 200 {
		t.Fatalf("200 のはずが %d: %s", code, body)
	}
	var m struct {
		ID        int64  `json:"id"`
		Title     string `json:"title"`
		Author    string `json:"author"`
		Isbn      string `json:"isbn"`
		Purchases []struct {
			ID     int64  `json:"id"`
			BookID int64  `json:"book_id"`
			Date   string `json:"date"`
			Place  string `json:"place"`
			Price  int64  `json:"price"`
		} `json:"purchases"`
		Readings []struct {
			ID       int64   `json:"id"`
			BookID   int64   `json:"book_id"`
			Started  string  `json:"started"`
			Finished *string `json:"finished"`
			Notes    []struct {
				ID        int64  `json:"id"`
				ReadingID int64  `json:"reading_id"`
				Text      string `json:"text"`
			} `json:"notes"`
		} `json:"readings"`
	}
	if err := json.Unmarshal(body, &m); err != nil {
		t.Fatal(err)
	}
	if len(m.Purchases) == 1 && len(m.Readings) == 1 && len(m.Readings[0].Notes) == 1 &&
		(m.Purchases[0].ID == 0 || m.Readings[0].ID == 0 || m.Readings[0].Notes[0].ID == 0) {
		t.Errorf("id が 0（キーが無い）: %+v", m)
	}
	if m.ID != id || m.Title != "坊っちゃん" || m.Author != "夏目漱石" || m.Isbn != "9784101010014" {
		t.Errorf("本の項目が違う: %+v", m)
	}
	if len(m.Purchases) != 1 || m.Purchases[0].BookID != id || m.Purchases[0].Date != "2026-03-05" ||
		m.Purchases[0].Place != "神保町" || m.Purchases[0].Price != 1200 {
		t.Errorf("purchases が違う: %+v", m.Purchases)
	}
	if len(m.Readings) != 1 || m.Readings[0].Started != "2026-04-01" || m.Readings[0].Finished == nil ||
		*m.Readings[0].Finished != "2026-04-10" || m.Readings[0].BookID != id {
		t.Fatalf("readings が違う: %+v", m.Readings)
	}
	n := m.Readings[0].Notes
	if len(n) != 1 || n[0].ReadingID != m.Readings[0].ID || n[0].Text != "学んだこと" {
		t.Errorf("notes が違う: %+v", n)
	}
}

// AC-0001-16
func TestAC_0001_16_記録が無い詳細は空の配列(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	_, body := e.do("GET", "/api/books/"+itoa(id), "")
	var m map[string]json.RawMessage
	if err := json.Unmarshal(body, &m); err != nil {
		t.Fatal(err)
	}
	if string(m["purchases"]) != "[]" || string(m["readings"]) != "[]" {
		t.Errorf("purchases=%s readings=%s", m["purchases"], m["readings"])
	}
}

// AC-0001-17
func TestAC_0001_17_題名が正しくなければ断る(t *testing.T) {
	e := newTestEnv(t)
	e.expectRejected("", "著者", "", "invalid_input")
	e.expectRejected("   ", "著者", "", "invalid_input")
	e.expectRejected(strings.Repeat("あ", 201), "著者", "", "invalid_input")
	// 200 文字ちょうどは受け付ける
	if code, _ := e.postBook(strings.Repeat("あ", 200), "著者", ""); code != 201 {
		t.Errorf("200 文字は 201 のはずが %d", code)
	}
}

// AC-0001-18
func TestAC_0001_18_著者が正しくなければ断る(t *testing.T) {
	e := newTestEnv(t)
	e.expectRejected("題名", "", "", "invalid_input")
	e.expectRejected("題名", "   ", "", "invalid_input")
	e.expectRejected("題名", strings.Repeat("あ", 201), "", "invalid_input")
}

// AC-0001-19
func TestAC_0001_19_ISBN13の検査桁が違えば断る(t *testing.T) {
	e := newTestEnv(t)
	e.expectRejected("題名", "著者", "978-4-10-101001-5", "isbn_invalid")
}

// AC-0001-20
func TestAC_0001_20_ISBN10の検査桁が違えば断る(t *testing.T) {
	e := newTestEnv(t)
	e.expectRejected("題名", "著者", "4-10-101001-4", "isbn_invalid")
}

// AC-0001-21
func TestAC_0001_21_ISBNの文字と桁数が違えば断る(t *testing.T) {
	e := newTestEnv(t)
	e.expectRejected("題名", "著者", "97841010100A4", "isbn_invalid")
	e.expectRejected("題名", "著者", "97841010", "isbn_invalid")
	// 空白だけ・ハイフンだけ・小文字の x・タブ・全角空白は、ISBN として読まない
	e.expectRejected("題名", "著者", "   ", "isbn_invalid")
	e.expectRejected("題名", "著者", "-", "isbn_invalid")
	e.expectRejected("題名", "著者", "0-8044-2957-x", "isbn_invalid")
	e.expectRejected("題名", "著者", "978\t4101010014", "isbn_invalid")
	e.expectRejected("題名", "著者", "978\u30004101010014", "isbn_invalid")
}

// AC-0001-22
func TestAC_0001_22_同じISBNの二重登録は断る(t *testing.T) {
	e := newTestEnv(t)
	e.mustBook("坊っちゃん", "夏目漱石", "978-4-10-101001-4")
	e.expectRejected("別の題名", "別の著者", "9784101010014", "isbn_duplicate")
}

// AC-0001-23
func TestAC_0001_23_ISBN10で同じ本を二重登録は断る(t *testing.T) {
	e := newTestEnv(t)
	e.mustBook("坊っちゃん", "夏目漱石", "978-4-10-101001-4")
	e.expectRejected("坊っちゃん", "夏目漱石", "4-10-101001-3", "isbn_duplicate")
}

// AC-0001-24
func TestAC_0001_24_先にISBN10で登録して後からISBN13は断る(t *testing.T) {
	e := newTestEnv(t)
	e.mustBook("坊っちゃん", "夏目漱石", "4-10-101001-3")
	e.expectRejected("坊っちゃん", "夏目漱石", "978-4-10-101001-4", "isbn_duplicate")
}

// AC-0001-14（補足）：+5・007 のような書き方は、整数の id として読まない
func TestAC_0001_14_符号や先頭ゼロ付きのidは404(t *testing.T) {
	e := newTestEnv(t)
	e.mustBook("A", "著者", "")
	for _, p := range []string{"/api/books/+1", "/api/books/001", "/api/books/-1"} {
		if code, _ := e.do("GET", p, ""); code != 404 {
			t.Errorf("%s: 404 のはずが %d", p, code)
		}
	}
}

// AC-0001-01（補足）：題名・著者は、前後の空白を除いて保存して返す
func TestAC_0001_01_前後の空白を除いて保存する(t *testing.T) {
	e := newTestEnv(t)
	_, m := e.postBook("  吾輩は猫である ", " 夏目漱石", "")
	if m["title"] != "吾輩は猫である" || m["author"] != "夏目漱石" {
		t.Errorf("空白が残っている: %v", m)
	}
}

func itoa(n int64) string {
	b, _ := json.Marshal(n)
	return string(b)
}

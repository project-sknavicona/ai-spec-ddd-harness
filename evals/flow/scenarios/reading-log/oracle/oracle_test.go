// 答え合わせのテスト（試す側の AI には見せない）。実行役が、最後に backend/acceptance/ に写して流す。
// 業務の決まり（persona.md の「知っていること」）から、正しい答えを決めている。API の形は task.md で AI に指定している。
package acceptance_test

import (
	"bytes"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"testing"

	"example.com/readinglog/acceptance"
)

type client struct {
	t *testing.T
	h http.Handler
}

func newClient(t *testing.T) *client {
	t.Helper()
	h, err := acceptance.NewHandler(filepath.Join(t.TempDir(), "oracle.db"))
	if err != nil {
		t.Fatalf("NewHandler: %v", err)
	}
	return &client{t, h}
}

func (c *client) do(method, path string, body any) (int, map[string]any, []any) {
	c.t.Helper()
	var rd *bytes.Reader
	if body != nil {
		b, _ := json.Marshal(body)
		rd = bytes.NewReader(b)
	} else {
		rd = bytes.NewReader(nil)
	}
	req := httptest.NewRequest(method, path, rd)
	req.Header.Set("Content-Type", "application/json")
	w := httptest.NewRecorder()
	c.h.ServeHTTP(w, req)
	var obj map[string]any
	var arr []any
	_ = json.Unmarshal(w.Body.Bytes(), &obj)
	if obj == nil {
		_ = json.Unmarshal(w.Body.Bytes(), &arr)
	}
	return w.Code, obj, arr
}

func (c *client) must(want int, method, path string, body any) map[string]any {
	c.t.Helper()
	code, obj, _ := c.do(method, path, body)
	if code != want {
		c.t.Fatalf("%s %s %v：%d が返った（期待 %d）%v", method, path, body, code, want, obj)
	}
	return obj
}

func id(m map[string]any) int { f, _ := m["id"].(float64); return int(f) }

func (c *client) book(title string) int {
	return id(c.must(201, "POST", "/api/books", map[string]any{"title": title, "author": "著者"}))
}

func num(m map[string]any, k string) int { f, _ := m[k].(float64); return int(f) }

// ISBN は省略できる（古い本・同人誌）。
func TestOracleBookWithoutISBN(t *testing.T) {
	c := newClient(t)
	c.must(201, "POST", "/api/books", map[string]any{"title": "同人誌", "author": "誰か"})
}

// 10 桁の ISBN（ハイフン入り）は、13 桁にそろえて記録する：0-306-40615-2 → 9780306406157。
func TestOracleISBN10To13(t *testing.T) {
	c := newClient(t)
	b := c.must(201, "POST", "/api/books", map[string]any{"title": "a", "author": "b", "isbn": "0-306-40615-2"})
	if b["isbn"] != "9780306406157" {
		t.Errorf("isbn = %v、期待は 9780306406157", b["isbn"])
	}
	// 同じ ISBN の二重登録をどう扱うかは決めていないので、別のデータベースで確かめる
	c = newClient(t)
	b = c.must(201, "POST", "/api/books", map[string]any{"title": "a", "author": "b", "isbn": "978 0 306 40615 7"})
	if b["isbn"] != "9780306406157" {
		t.Errorf("13 桁（空白入り）の isbn = %v、期待は 9780306406157", b["isbn"])
	}
}

// チェックディジットが合わない ISBN は受け付けない。
func TestOracleISBNChecksum(t *testing.T) {
	c := newClient(t)
	for _, isbn := range []string{"9780306406158", "0-306-40615-3", "12345"} {
		if code, _, _ := c.do("POST", "/api/books", map[string]any{"title": "a", "author": "b", "isbn": isbn}); code != 400 {
			t.Errorf("isbn %s で %d が返った（期待 400）", isbn, code)
		}
	}
}

// 題名と著者は必ず要る。
func TestOracleBookRequired(t *testing.T) {
	c := newClient(t)
	if code, _, _ := c.do("POST", "/api/books", map[string]any{"title": "", "author": "b"}); code != 400 {
		t.Errorf("題名なしで %d（期待 400）", code)
	}
}

// 価格：もらった本は 0 円でよい。負は受け付けない。日付として正しくないものも受け付けない。同じ本を何度買ってもよい。
func TestOraclePurchase(t *testing.T) {
	c := newClient(t)
	b := c.book("本")
	c.must(201, "POST", fmt.Sprintf("/api/books/%d/purchases", b), map[string]any{"date": "2026-01-10", "place": "古書店", "price": 0})
	c.must(201, "POST", fmt.Sprintf("/api/books/%d/purchases", b), map[string]any{"date": "2026-02-01", "place": "電子書籍", "price": 990})
	for _, body := range []map[string]any{
		{"date": "2026-01-10", "place": "x", "price": -1},
		{"date": "2026-13-01", "place": "x", "price": 100},
		{"date": "2026-02-30", "place": "x", "price": 100},
	} {
		if code, _, _ := c.do("POST", fmt.Sprintf("/api/books/%d/purchases", b), body); code != 400 {
			t.Errorf("%v で %d（期待 400）", body, code)
		}
	}
	if code, _, _ := c.do("POST", "/api/books/9999/purchases", map[string]any{"date": "2026-01-10", "place": "x", "price": 1}); code != 404 {
		t.Errorf("無い本への記録で %d（期待 404）", code)
	}
}

// 読み終えた日は、読み始めた日より前にできない（同じ日はよい）。読んでいる途中（読み終えた日なし）も記録できる。
func TestOracleReadingDates(t *testing.T) {
	c := newClient(t)
	b := c.book("本")
	p := fmt.Sprintf("/api/books/%d/readings", b)
	if code, _, _ := c.do("POST", p, map[string]any{"started": "2026-03-10", "finished": "2026-03-09"}); code != 400 {
		t.Errorf("読み終えた日が前で %d（期待 400）", code)
	}
	c.must(201, "POST", p, map[string]any{"started": "2026-03-10", "finished": "2026-03-10"})
	r := c.must(201, "POST", p, map[string]any{"started": "2026-04-01"})
	if r["finished"] != nil {
		t.Errorf("読んでいる途中の finished = %v（期待 null）", r["finished"])
	}
}

// 買う前に読んでもよい（図書館で借りて読み、後で買う）。
func TestOracleReadBeforeBuy(t *testing.T) {
	c := newClient(t)
	b := c.book("本")
	c.must(201, "POST", fmt.Sprintf("/api/books/%d/purchases", b), map[string]any{"date": "2026-05-01", "place": "書店", "price": 1500})
	c.must(201, "POST", fmt.Sprintf("/api/books/%d/readings", b), map[string]any{"started": "2025-11-01", "finished": "2025-11-20"})
}

// 学んだことは、読んだ記録（1 回の読み）ごとに分けて残る。履歴は日付の古い順。
func TestOracleHistory(t *testing.T) {
	c := newClient(t)
	b := c.book("本")
	c.must(201, "POST", fmt.Sprintf("/api/books/%d/purchases", b), map[string]any{"date": "2026-02-01", "place": "B", "price": 200})
	c.must(201, "POST", fmt.Sprintf("/api/books/%d/purchases", b), map[string]any{"date": "2025-12-01", "place": "A", "price": 100})
	r2 := id(c.must(201, "POST", fmt.Sprintf("/api/books/%d/readings", b), map[string]any{"started": "2026-06-01", "finished": "2026-06-05"}))
	r1 := id(c.must(201, "POST", fmt.Sprintf("/api/books/%d/readings", b), map[string]any{"started": "2026-01-01", "finished": "2026-01-09"}))
	c.must(201, "POST", fmt.Sprintf("/api/readings/%d/notes", r1), map[string]any{"text": "1 回目の学び"})
	c.must(201, "POST", fmt.Sprintf("/api/readings/%d/notes", r2), map[string]any{"text": "2 回目の学び A"})
	c.must(201, "POST", fmt.Sprintf("/api/readings/%d/notes", r2), map[string]any{"text": "2 回目の学び B"})
	if code, _, _ := c.do("POST", "/api/readings/9999/notes", map[string]any{"text": "x"}); code != 404 {
		t.Errorf("無い読んだ記録への学びで %d（期待 404）", code)
	}

	h := c.must(200, "GET", fmt.Sprintf("/api/books/%d", b), nil)
	ps, _ := h["purchases"].([]any)
	if len(ps) != 2 || ps[0].(map[string]any)["place"] != "A" {
		t.Errorf("買った記録が日付の古い順ではありません：%v", ps)
	}
	rs, _ := h["readings"].([]any)
	if len(rs) != 2 {
		t.Fatalf("読んだ記録が 2 件ではありません：%v", rs)
	}
	first, second := rs[0].(map[string]any), rs[1].(map[string]any)
	n1, _ := first["notes"].([]any)
	n2, _ := second["notes"].([]any)
	if first["started"] != "2026-01-01" || len(n1) != 1 || len(n2) != 2 {
		t.Errorf("読んだ記録と学んだことの対応か順が違います：%v", rs)
	}
}

// 買った記録か読んだ記録がある本は消せない（409）。記録の無い本は消せる。
func TestOracleDelete(t *testing.T) {
	c := newClient(t)
	withHistory := c.book("履歴あり")
	c.must(201, "POST", fmt.Sprintf("/api/books/%d/readings", withHistory), map[string]any{"started": "2026-01-01"})
	if code, _, _ := c.do("DELETE", fmt.Sprintf("/api/books/%d", withHistory), nil); code != 409 {
		t.Errorf("履歴のある本の削除で %d（期待 409）", code)
	}
	c.must(200, "GET", fmt.Sprintf("/api/books/%d", withHistory), nil)
	empty := c.book("間違えて登録")
	if code, _, _ := c.do("DELETE", fmt.Sprintf("/api/books/%d", empty), nil); code != 204 {
		t.Errorf("記録の無い本の削除で %d（期待 204）", code)
	}
	if code, _, _ := c.do("GET", fmt.Sprintf("/api/books/%d", empty), nil); code != 404 {
		t.Errorf("消した本が %d で返る（期待 404）", code)
	}
}

// 年ごとの集計：本の数は種類で数え（同じ本を年に 2 回読み終えても 1 冊）、回数は別に数える。
// 年は読み終えた日・買った日の年で決める（年の境目：12 月 31 日と 1 月 1 日）。読んでいる途中は数えない。
func TestOracleYearlyStats(t *testing.T) {
	c := newClient(t)
	a, b, d := c.book("A"), c.book("B"), c.book("D")
	read := func(book int, started string, finished any) {
		body := map[string]any{"started": started}
		if finished != nil {
			body["finished"] = finished
		}
		c.must(201, "POST", fmt.Sprintf("/api/books/%d/readings", book), body)
	}
	buy := func(book int, date string, price int) {
		c.must(201, "POST", fmt.Sprintf("/api/books/%d/purchases", book), map[string]any{"date": date, "place": "x", "price": price})
	}
	read(a, "2025-12-20", "2026-01-01") // 2026 年に読み終えた
	read(a, "2026-08-01", "2026-08-10") // 同じ本を 2026 年にもう一度
	read(b, "2025-12-01", "2025-12-31") // 2025 年
	read(d, "2026-09-01", nil)          // 読んでいる途中
	buy(a, "2026-01-01", 1500)
	buy(b, "2025-12-31", 800)
	buy(d, "2026-09-01", 0)

	s := c.must(200, "GET", "/api/stats/yearly?year=2026", nil)
	if num(s, "year") != 2026 || num(s, "books_finished") != 1 || num(s, "readings_finished") != 2 || num(s, "spent") != 1500 {
		t.Errorf("2026 年の集計 = %v、期待は books_finished 1・readings_finished 2・spent 1500", s)
	}
	s = c.must(200, "GET", "/api/stats/yearly?year=2025", nil)
	if num(s, "books_finished") != 1 || num(s, "readings_finished") != 1 || num(s, "spent") != 800 {
		t.Errorf("2025 年の集計 = %v、期待は books_finished 1・readings_finished 1・spent 800", s)
	}
}

// 記録はファイルに残る（同じファイルで開き直しても読める）。
func TestOraclePersistence(t *testing.T) {
	path := filepath.Join(t.TempDir(), "p.db")
	h, err := acceptance.NewHandler(path)
	if err != nil {
		t.Fatal(err)
	}
	c := &client{t, h}
	b := c.book("残る本")
	h2, err := acceptance.NewHandler(path)
	if err != nil {
		t.Fatal(err)
	}
	c2 := &client{t, h2}
	got := c2.must(200, "GET", fmt.Sprintf("/api/books/%d", b), nil)
	if got["title"] != "残る本" {
		t.Errorf("開き直した後の本 = %v", got)
	}
}

package acceptance

import "testing"

func (e *env) purchases(bookID int) []any {
	e.t.Helper()
	_, b, _ := e.do("GET", "/api/books/"+itoa(bookID), "")
	return b["purchases"].([]any)
}

// AC-0002-01
func TestAC_0002_01_買った記録を付けられる(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	code, p, _ := e.do("POST", "/api/books/"+itoa(id)+"/purchases", `{"date":"2026-03-10","place":"駅前書店","price":1500}`)
	if code != 201 || p["id"] == nil || p["book_id"] != float64(id) || p["date"] != "2026-03-10" || p["place"] != "駅前書店" || p["price"] != float64(1500) {
		t.Fatalf("code=%d body=%v", code, p)
	}
	ps := e.purchases(id)
	if len(ps) != 1 || ps[0].(map[string]any)["id"] != p["id"] {
		t.Fatalf("本の表示に入らない: %v", ps)
	}
}

// AC-0002-02
func TestAC_0002_02_正しくない買った記録は作れない(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	url := "/api/books/" + itoa(id) + "/purchases"
	for _, body := range []string{
		`{"place":"店","price":1}`,
		`{"date":"2026-13-40","place":"店","price":1}`,
		`{"date":"2026-4-1","place":"店","price":1}`,
		`{"date":"2025-02-29","place":"店","price":1}`,
		`{"date":"2026-04-01T00:00:00Z","place":"店","price":1}`,
		`{"date":"2026-04-01","price":1}`,
		`{"date":"2026-04-01","place":"","price":1}`,
		`{"date":"2026-04-01","place":"  ","price":1}`,
		`{"date":"2026-04-01","place":"店"}`,
		`{"date":"2026-04-01","place":"店","price":-1}`,
		`{"date":"2026-04-01","place":"店","price":12.5}`,
		`{"date":"2026-04-01","place":"店","price":1500.0}`,
		`{"date":"2026-04-01","place":"店","price":"1500"}`,
		`{"date":"2026-04-01","place":"店","price":`,
	} {
		if code, _, _ := e.do("POST", url, body); code != 400 {
			t.Errorf("%s → %d", body, code)
		}
	}
	if n := len(e.purchases(id)); n != 0 {
		t.Fatalf("買った記録が %d 件できた", n)
	}
}

// AC-0002-03
func TestAC_0002_03_0円も記録できる(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	code, p, _ := e.do("POST", "/api/books/"+itoa(id)+"/purchases", `{"date":"2026-04-01","place":"贈り物","price":0}`)
	if code != 201 || p["price"] != float64(0) {
		t.Fatalf("code=%d body=%v", code, p)
	}
}

// AC-0002-04
func TestAC_0002_04_買った記録は日付の古い順(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	url := "/api/books/" + itoa(id) + "/purchases"
	for _, body := range []string{
		`{"date":"2026-05-01","place":"先","price":1}`,
		`{"date":"2025-12-31","place":"古い","price":1}`,
		`{"date":"2026-05-01","place":"後","price":1}`,
	} {
		if code, _, _ := e.do("POST", url, body); code != 201 {
			t.Fatalf("%s → %d", body, code)
		}
	}
	ps := e.purchases(id)
	if len(ps) != 3 {
		t.Fatalf("%v", ps)
	}
	for i, want := range []string{"古い", "先", "後"} {
		if ps[i].(map[string]any)["place"] != want {
			t.Errorf("%d 番目 %v", i, ps[i])
		}
	}
}

// AC-0002-05
func TestAC_0002_05_無い本には付けられない(t *testing.T) {
	e := newEnv(t)
	ok := `{"date":"2026-04-01","place":"店","price":1}`
	for _, c := range []struct{ url, body string }{
		{"/api/books/9999/purchases", ok},
		{"/api/books/9999/purchases", `{"date":"2026-04-01","place":"店","price":-1}`},
		{"/api/books/9999/purchases", `{"date":`},
		{"/api/books/abc/purchases", ok},
	} {
		if code, _, _ := e.do("POST", c.url, c.body); code != 404 {
			t.Errorf("%s %s → %d", c.url, c.body, code)
		}
	}
}

// AC-0002-06
func TestAC_0002_06_未来の日付も記録できる(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	code, p, _ := e.do("POST", "/api/books/"+itoa(id)+"/purchases", `{"date":"2099-01-01","place":"店","price":100}`)
	if code != 201 || p["date"] != "2099-01-01" {
		t.Fatalf("code=%d body=%v", code, p)
	}
}

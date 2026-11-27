package acceptance

import "testing"

func (e *env) stats(query string) (int, map[string]any) {
	e.t.Helper()
	code, m, _ := e.do("GET", "/api/stats/yearly"+query, "")
	return code, m
}

// stats200 は、200 で返ることも確かめる。
func (e *env) stats200(query string) map[string]any {
	e.t.Helper()
	code, m := e.stats(query)
	if code != 200 {
		e.t.Fatalf("%s → %d", query, code)
	}
	return m
}

func (e *env) finishedOn(bookID int, started, finished string) {
	e.t.Helper()
	e.newReading(bookID, `{"started":"`+started+`","finished":"`+finished+`"}`)
}

func (e *env) bought(bookID int, date string, price int) {
	e.t.Helper()
	body := `{"date":"` + date + `","place":"店","price":` + itoa(price) + `}`
	if code, _, _ := e.do("POST", "/api/books/"+itoa(bookID)+"/purchases", body); code != 201 {
		e.t.Fatalf("買った記録が作れない %s → %d", body, code)
	}
}

func wantStats(t *testing.T, got map[string]any, year, books, readings, spent int) {
	t.Helper()
	want := map[string]any{"year": float64(year), "books_finished": float64(books), "readings_finished": float64(readings), "spent": float64(spent)}
	for k, v := range want {
		if got[k] != v {
			t.Errorf("%s = %v（期待 %v）: %v", k, got[k], v, got)
		}
	}
}

// AC-0004-01
func TestAC_0004_01_記録が無ければ全部0(t *testing.T) {
	e := newEnv(t)
	code, got := e.stats("?year=2026")
	if code != 200 {
		t.Fatal(code)
	}
	wantStats(t, got, 2026, 0, 0, 0)
}

// AC-0004-02
func TestAC_0004_02_読み終えた日の年で数える(t *testing.T) {
	e := newEnv(t)
	a, b, c := e.newBook("A", "a", ""), e.newBook("B", "b", ""), e.newBook("C", "c", "")
	e.finishedOn(a, "2026-01-01", "2026-02-01")
	e.finishedOn(a, "2026-08-01", "2026-09-01")
	e.finishedOn(b, "2026-12-01", "2026-12-31")
	e.finishedOn(c, "2025-12-01", "2025-12-31")
	e.finishedOn(c, "2026-12-31", "2027-01-01")
	code, got := e.stats("?year=2026")
	if code != 200 {
		t.Fatal(code)
	}
	wantStats(t, got, 2026, 2, 3, 0)
}

// AC-0004-03
func TestAC_0004_03_読み終えていない記録は数えない(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("A", "a", "")
	e.newReading(id, `{"started":"2026-03-01"}`)
	got := e.stats200("?year=2026")
	wantStats(t, got, 2026, 0, 0, 0)
}

// AC-0004-04
func TestAC_0004_04_年をまたいだ読書は読み終えた年に数える(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("A", "a", "")
	e.finishedOn(id, "2025-12-20", "2026-01-05")
	got := e.stats200("?year=2025")
	wantStats(t, got, 2025, 0, 0, 0)
	got = e.stats200("?year=2026")
	wantStats(t, got, 2026, 1, 1, 0)
}

// AC-0004-05
func TestAC_0004_05_使った金額は買った日の年で合計する(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("A", "a", "")
	e.bought(id, "2026-01-01", 1000)
	e.bought(id, "2026-12-31", 500)
	e.bought(id, "2025-12-31", 300)
	e.bought(id, "2027-01-01", 200)
	e.bought(id, "2026-06-01", 0)
	got := e.stats200("?year=2026")
	wantStats(t, got, 2026, 0, 0, 1500)
}

// AC-0004-06
func TestAC_0004_06_買った年と読み終えた年が違う(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("A", "a", "")
	e.bought(id, "2025-12-01", 1200)
	e.finishedOn(id, "2026-01-01", "2026-02-01")
	got := e.stats200("?year=2026")
	wantStats(t, got, 2026, 1, 1, 0)
	got = e.stats200("?year=2025")
	wantStats(t, got, 2025, 0, 0, 1200)
}

// AC-0004-07
func TestAC_0004_07_年が正しくないと400(t *testing.T) {
	e := newEnv(t)
	e.newBook("A", "a", "")
	for _, q := range []string{"", "?year=", "?year=abc", "?year=2026abc", "?year=26", "?year=0999", "?year=20260", "?year=-2026", "?year=%202026", "?year=2026&year=2027x"} {
		if code, _ := e.stats(q); code != 400 {
			t.Errorf("%q → %d", q, code)
		}
	}
}

// AC-0004-08
func TestAC_0004_08_同じ題名でも本の種類は登録ごとに数える(t *testing.T) {
	e := newEnv(t)
	a, b := e.newBook("こころ", "夏目漱石", ""), e.newBook("こころ", "夏目漱石", "")
	e.finishedOn(a, "2026-01-01", "2026-02-01")
	e.finishedOn(b, "2026-03-01", "2026-04-01")
	got := e.stats200("?year=2026")
	wantStats(t, got, 2026, 2, 2, 0)
}

// AC-0004-09
func TestAC_0004_09_年の両端は受け付ける(t *testing.T) {
	e := newEnv(t)
	for _, y := range []int{1000, 9999} {
		code, got := e.stats("?year=" + itoa(y))
		if code != 200 {
			t.Fatalf("year=%d → %d", y, code)
		}
		wantStats(t, got, y, 0, 0, 0)
	}
}

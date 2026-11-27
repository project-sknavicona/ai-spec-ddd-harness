package acceptance

import "testing"

func (e *env) readings(bookID int) []any {
	e.t.Helper()
	_, b, _ := e.do("GET", "/api/books/"+itoa(bookID), "")
	return b["readings"].([]any)
}

func (e *env) newReading(bookID int, body string) map[string]any {
	e.t.Helper()
	code, r, _ := e.do("POST", "/api/books/"+itoa(bookID)+"/readings", body)
	if code != 201 {
		e.t.Fatalf("読んだ記録が作れない %s → %d", body, code)
	}
	return r
}

func idOf(m map[string]any) int { return int(m["id"].(float64)) }

// AC-0003-01
func TestAC_0003_01_読んだ記録を付けられる(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	code, r, _ := e.do("POST", "/api/books/"+itoa(id)+"/readings", `{"started":"2026-04-01","finished":"2026-04-20"}`)
	if code != 201 || r["id"] == nil || r["book_id"] != float64(id) || r["started"] != "2026-04-01" || r["finished"] != "2026-04-20" {
		t.Fatalf("code=%d body=%v", code, r)
	}
	if rs := e.readings(id); len(rs) != 1 {
		t.Fatalf("本の表示に入らない: %v", rs)
	}
}

// AC-0003-02
func TestAC_0003_02_読み終えた日は省ける(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	for _, body := range []string{`{"started":"2026-04-01"}`, `{"started":"2026-04-01","finished":null}`} {
		code, r, _ := e.do("POST", "/api/books/"+itoa(id)+"/readings", body)
		if v, ok := r["finished"]; code != 201 || !ok || v != nil {
			t.Errorf("%s → %d %v", body, code, r)
		}
	}
	for i, r := range e.readings(id) {
		if v, ok := r.(map[string]any)["finished"]; !ok || v != nil {
			t.Errorf("本の表示の %d 番目の finished が null でない: %v", i, r)
		}
	}
}

// AC-0003-03
func TestAC_0003_03_正しくない読んだ記録は作れない(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	for _, body := range []string{
		`{"finished":"2026-04-20"}`,
		`{"started":"2026-02-30"}`,
		`{"started":"2026-4-1"}`,
		`{"started":"2026-04-01","finished":"abc"}`,
		`{"started":"2026-04-10","finished":"2026-04-09"}`,
		`{"started":`,
	} {
		if code, _, _ := e.do("POST", "/api/books/"+itoa(id)+"/readings", body); code != 400 {
			t.Errorf("%s → %d", body, code)
		}
	}
	if n := len(e.readings(id)); n != 0 {
		t.Fatalf("読んだ記録が %d 件できた", n)
	}
}

// AC-0003-04
func TestAC_0003_04_同じ日に読み終えてもよい(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	r := e.newReading(id, `{"started":"2026-04-10","finished":"2026-04-10"}`)
	if r["finished"] != "2026-04-10" {
		t.Fatalf("finished %v", r["finished"])
	}
	rs := e.readings(id)
	if len(rs) != 1 || rs[0].(map[string]any)["finished"] != "2026-04-10" {
		t.Fatalf("本の表示に入らない: %v", rs)
	}
}

// AC-0003-05
func TestAC_0003_05_読み終えた日を後から入れられる(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	r := e.newReading(id, `{"started":"2026-04-01"}`)
	code, got, _ := e.do("PATCH", "/api/readings/"+itoa(idOf(r)), `{"finished":"2026-04-20"}`)
	if code != 200 || got["finished"] != "2026-04-20" || got["id"] != r["id"] || got["book_id"] != float64(id) || got["started"] != "2026-04-01" {
		t.Fatalf("code=%d body=%v", code, got)
	}
	rs := e.readings(id)
	if len(rs) != 1 || rs[0].(map[string]any)["finished"] != "2026-04-20" {
		t.Fatalf("本の表示に入らない: %v", rs)
	}
}

// AC-0003-06
func TestAC_0003_06_正しくない読み終えた日は入れられない(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	r := e.newReading(id, `{"started":"2026-04-01"}`)
	for _, body := range []string{`{"finished":"2026-03-31"}`, `{"finished":"abc"}`, `{}`, `{"finished":null}`} {
		if code, _, _ := e.do("PATCH", "/api/readings/"+itoa(idOf(r)), body); code != 400 {
			t.Errorf("%s → %d", body, code)
		}
	}
	if v := e.readings(id)[0].(map[string]any)["finished"]; v != nil {
		t.Fatalf("読み終えた日が入った: %v", v)
	}
}

// AC-0003-07
func TestAC_0003_07_読み終えた日は変えられない(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	r := e.newReading(id, `{"started":"2026-04-01","finished":"2026-04-20"}`)
	for _, body := range []string{`{"finished":"2026-04-25"}`, `{"finished":"2026-04-20"}`, `{"finished":"abc"}`, `{"finished":null}`} {
		if code, _, _ := e.do("PATCH", "/api/readings/"+itoa(idOf(r)), body); code != 409 {
			t.Errorf("%s → %d", body, code)
		}
	}
	if v := e.readings(id)[0].(map[string]any)["finished"]; v != "2026-04-20" {
		t.Fatalf("読み終えた日が変わった: %v", v)
	}
}

// AC-0003-08
func TestAC_0003_08_学んだことを何件でも付けられる(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	r := e.newReading(id, `{"started":"2026-04-01"}`)
	url := "/api/readings/" + itoa(idOf(r)) + "/notes"
	for _, text := range []string{"構造を先に決める", "理由を書く"} {
		code, n, _ := e.do("POST", url, `{"text":"`+text+`"}`)
		if code != 201 || n["id"] == nil || n["reading_id"] != r["id"] || n["text"] != text {
			t.Fatalf("code=%d body=%v", code, n)
		}
	}
	other := e.newReading(id, `{"started":"2026-05-01"}`)
	otherURL := "/api/readings/" + itoa(idOf(other)) + "/notes"
	e.do("POST", otherURL, `{"text":"別の記録の 1 件目"}`)
	e.do("POST", url, `{"text":"三つ目"}`)
	e.do("POST", otherURL, `{"text":"別の記録の 2 件目"}`)
	rs := e.readings(id)
	ns := rs[0].(map[string]any)["notes"].([]any)
	if len(ns) != 3 || ns[0].(map[string]any)["text"] != "構造を先に決める" || ns[1].(map[string]any)["text"] != "理由を書く" || ns[2].(map[string]any)["text"] != "三つ目" {
		t.Fatalf("学んだことの並び %v", ns)
	}
	ons := rs[1].(map[string]any)["notes"].([]any)
	if len(ons) != 2 || ons[0].(map[string]any)["text"] != "別の記録の 1 件目" || ons[1].(map[string]any)["text"] != "別の記録の 2 件目" {
		t.Fatalf("別の記録の学んだこと %v", ons)
	}
}

// AC-0003-09
func TestAC_0003_09_空の学んだことは付けられない(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	r := e.newReading(id, `{"started":"2026-04-01"}`)
	for _, body := range []string{`{}`, `{"text":""}`, `{"text":"  "}`, `{"text":123}`} {
		if code, _, _ := e.do("POST", "/api/readings/"+itoa(idOf(r))+"/notes", body); code != 400 {
			t.Errorf("%s → %d", body, code)
		}
	}
	if ns := e.readings(id)[0].(map[string]any)["notes"].([]any); len(ns) != 0 {
		t.Fatalf("学んだことが %d 件できた", len(ns))
	}
}

// AC-0003-10
func TestAC_0003_10_読んだ記録は読み始めた日の古い順(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	first := e.newReading(id, `{"started":"2026-06-01"}`)
	old := e.newReading(id, `{"started":"2026-01-01"}`)
	second := e.newReading(id, `{"started":"2026-06-01"}`)
	rs := e.readings(id)
	if len(rs) != 3 {
		t.Fatalf("%v", rs)
	}
	for i, want := range []map[string]any{old, first, second} {
		if rs[i].(map[string]any)["id"] != want["id"] {
			t.Errorf("%d 番目 %v", i, rs[i])
		}
	}
}

// AC-0003-11
func TestAC_0003_11_無いものには付けられない(t *testing.T) {
	e := newEnv(t)
	for _, c := range []struct{ method, url, body string }{
		{"POST", "/api/books/9999/readings", `{"started":"2026-04-01"}`},
		{"POST", "/api/books/9999/readings", `{"started":`},
		{"PATCH", "/api/readings/9999", `{"finished":"2026-04-20"}`},
		{"PATCH", "/api/readings/9999", `{"finished":"abc"}`},
		{"POST", "/api/readings/9999/notes", `{"text":"x"}`},
		{"POST", "/api/readings/9999/notes", `{"text":""}`},
		{"POST", "/api/books/abc/readings", `{"started":"2026-04-01"}`},
		{"PATCH", "/api/readings/abc", `{"finished":"2026-04-20"}`},
		{"POST", "/api/readings/abc/notes", `{"text":"x"}`},
	} {
		if code, _, _ := e.do(c.method, c.url, c.body); code != 404 {
			t.Errorf("%s %s %s → %d", c.method, c.url, c.body, code)
		}
	}
}

// AC-0003-12
func TestAC_0003_12_未来の日付も記録できる(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	future := e.newReading(id, `{"started":"2099-01-01"}`)
	if future["started"] != "2099-01-01" {
		t.Fatalf("started %v", future["started"])
	}
	r := e.newReading(id, `{"started":"2026-04-01"}`)
	code, got, _ := e.do("PATCH", "/api/readings/"+itoa(idOf(r)), `{"finished":"2099-02-01"}`)
	if code != 200 || got["finished"] != "2099-02-01" {
		t.Fatalf("PATCH → %d %v", code, got)
	}
	rs := e.readings(id)
	if len(rs) != 2 || rs[0].(map[string]any)["finished"] != "2099-02-01" || rs[1].(map[string]any)["started"] != "2099-01-01" {
		t.Fatalf("本の表示 %v", rs)
	}
}

// AC-0003-13
func TestAC_0003_13_読み終えた日以外は無視する(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	r := e.newReading(id, `{"started":"2026-04-01"}`)
	code, got, _ := e.do("PATCH", "/api/readings/"+itoa(idOf(r)), `{"finished":"2026-04-20","started":"2020-01-01"}`)
	if code != 200 || got["finished"] != "2026-04-20" || got["started"] != "2026-04-01" {
		t.Fatalf("code=%d body=%v", code, got)
	}
	rs := e.readings(id)[0].(map[string]any)
	if rs["started"] != "2026-04-01" {
		t.Fatalf("読み始めた日が変わった: %v", rs)
	}
}

// AC-0003-03・AC-0003-09 の補足：object でない本文、文字列でない日付
func TestAC_0003_03_09_object以外や型違いは400(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	r := e.newReading(id, `{"started":"2026-04-01"}`)
	for _, c := range []struct{ method, url, body string }{
		{"POST", "/api/books/" + itoa(id) + "/readings", `[]`},
		{"POST", "/api/books/" + itoa(id) + "/readings", `null`},
		{"POST", "/api/books/" + itoa(id) + "/readings", `{"started":123}`},
		{"POST", "/api/books/" + itoa(id) + "/readings", `{"started":"2026-04-01","finished":123}`},
		{"PATCH", "/api/readings/" + itoa(idOf(r)), `[]`},
		{"PATCH", "/api/readings/" + itoa(idOf(r)), `{"finished":123}`},
		{"POST", "/api/readings/" + itoa(idOf(r)) + "/notes", `[]`},
		{"POST", "/api/readings/" + itoa(idOf(r)) + "/notes", `null`},
	} {
		if code, _, _ := e.do(c.method, c.url, c.body); code != 400 {
			t.Errorf("%s %s %s → %d", c.method, c.url, c.body, code)
		}
	}
}

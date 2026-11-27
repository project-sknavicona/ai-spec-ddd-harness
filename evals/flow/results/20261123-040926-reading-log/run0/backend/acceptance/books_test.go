package acceptance

import (
	"database/sql"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"

	_ "modernc.org/sqlite"
)

type env struct {
	t    *testing.T
	h    http.Handler
	path string
}

func newEnv(t *testing.T) *env {
	t.Helper()
	path := filepath.Join(t.TempDir(), "test.db")
	h, err := NewHandler(path)
	if err != nil {
		t.Fatal(err)
	}
	return &env{t: t, h: h, path: path}
}

func (e *env) do(method, url, body string) (int, map[string]any, []any) {
	e.t.Helper()
	req := httptest.NewRequest(method, url, strings.NewReader(body))
	rec := httptest.NewRecorder()
	e.h.ServeHTTP(rec, req)
	var obj map[string]any
	var arr []any
	raw := rec.Body.Bytes()
	if len(raw) > 0 {
		if raw[0] == '[' {
			json.Unmarshal(raw, &arr)
		} else {
			json.Unmarshal(raw, &obj)
		}
	}
	return rec.Code, obj, arr
}

func (e *env) sql(q string, args ...any) {
	e.t.Helper()
	db, err := sql.Open("sqlite", "file:"+e.path)
	if err != nil {
		e.t.Fatal(err)
	}
	defer db.Close()
	if _, err := db.Exec(q, args...); err != nil {
		e.t.Fatal(err)
	}
}

func (e *env) newBook(title, author, isbn string) int {
	e.t.Helper()
	code, b, _ := e.do("POST", "/api/books", `{"title":"`+title+`","author":"`+author+`","isbn":"`+isbn+`"}`)
	if code != 201 {
		e.t.Fatalf("登録できない: %d", code)
	}
	return int(b["id"].(float64))
}

func (e *env) count() int {
	_, _, arr := e.do("GET", "/api/books", "")
	return len(arr)
}

// AC-0001-01
func TestAC_0001_01_登録して表示できる(t *testing.T) {
	e := newEnv(t)
	code, b, _ := e.do("POST", "/api/books", `{"title":"吾輩は猫である","author":"夏目漱石","isbn":"9784003101018"}`)
	if code != 201 || b["title"] != "吾輩は猫である" || b["author"] != "夏目漱石" || b["isbn"] != "9784003101018" || b["id"] == nil {
		t.Fatalf("code=%d body=%v", code, b)
	}
	id := int(b["id"].(float64))
	code, got, _ := e.do("GET", "/api/books/"+itoa(id), "")
	if code != 200 || got["title"] != "吾輩は猫である" || got["isbn"] != "9784003101018" {
		t.Fatalf("code=%d body=%v", code, got)
	}
}

func itoa(i int) string { b, _ := json.Marshal(i); return string(b) }

// AC-0001-02
func TestAC_0001_02_ISBNなしで登録できる(t *testing.T) {
	e := newEnv(t)
	code, b, _ := e.do("POST", "/api/books", `{"title":"こころ","author":"夏目漱石"}`)
	if code != 201 || b["isbn"] != "" {
		t.Fatalf("code=%d body=%v", code, b)
	}
}

// AC-0001-03
func TestAC_0001_03_同じ内容でも別の本になる(t *testing.T) {
	e := newEnv(t)
	body := `{"title":"こころ","author":"夏目漱石","isbn":"9784003101018"}`
	_, a, _ := e.do("POST", "/api/books", body)
	code, b, _ := e.do("POST", "/api/books", body)
	if code != 201 || a["id"] == b["id"] || e.count() != 2 {
		t.Fatalf("code=%d a=%v b=%v", code, a, b)
	}
}

// AC-0001-04
func TestAC_0001_04_題名か著者が無いと登録できない(t *testing.T) {
	e := newEnv(t)
	for _, body := range []string{
		`{"author":"A"}`, `{"title":"","author":"A"}`, `{"title":"T"}`, `{"title":"T","author":""}`,
	} {
		if code, _, _ := e.do("POST", "/api/books", body); code != 400 {
			t.Errorf("%s → %d", body, code)
		}
	}
	if e.count() != 0 {
		t.Fatal("一覧が空でない")
	}
}

// AC-0001-05
func TestAC_0001_05_一覧は登録の古い順(t *testing.T) {
	e := newEnv(t)
	if code, _, arr := e.do("GET", "/api/books", ""); code != 200 || arr == nil || len(arr) != 0 {
		t.Fatalf("空のとき code=%d arr=%v", code, arr)
	}
	e.newBook("A", "a", "")
	e.newBook("B", "b", "")
	e.newBook("C", "c", "")
	code, _, arr := e.do("GET", "/api/books", "")
	if code != 200 || len(arr) != 3 {
		t.Fatalf("code=%d arr=%v", code, arr)
	}
	for i, want := range []string{"A", "B", "C"} {
		if arr[i].(map[string]any)["title"] != want {
			t.Errorf("%d 番目 %v", i, arr[i])
		}
	}
}

// AC-0001-06
func TestAC_0001_06_本に記録を足して返す(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	empty := e.newBook("U", "B", "")
	e.sql(`INSERT INTO purchases(book_id,date,place,price) VALUES (?,?,?,?)`, id, "2026-03-10", "駅前書店", 1500)
	e.sql(`INSERT INTO readings(book_id,started,finished) VALUES (?,?,NULL)`, id, "2026-04-01")
	e.sql(`INSERT INTO notes(reading_id,text) VALUES ((SELECT id FROM readings WHERE book_id=?),'構造を先に決める')`, id)
	code, b, _ := e.do("GET", "/api/books/"+itoa(id), "")
	if code != 200 {
		t.Fatal(code)
	}
	ps := b["purchases"].([]any)
	rs := b["readings"].([]any)
	if len(ps) != 1 || len(rs) != 1 {
		t.Fatalf("%v", b)
	}
	p := ps[0].(map[string]any)
	if p["date"] != "2026-03-10" || p["place"] != "駅前書店" || p["price"] != float64(1500) || p["book_id"] != float64(id) || p["id"] == nil {
		t.Errorf("買った記録 %v", p)
	}
	r := rs[0].(map[string]any)
	if r["started"] != "2026-04-01" || r["finished"] != nil {
		t.Errorf("読んだ記録 %v", r)
	}
	ns := r["notes"].([]any)
	if len(ns) != 1 || ns[0].(map[string]any)["text"] != "構造を先に決める" || ns[0].(map[string]any)["reading_id"] != r["id"] {
		t.Errorf("学んだこと %v", ns)
	}
	_, eb, _ := e.do("GET", "/api/books/"+itoa(empty), "")
	for _, k := range []string{"purchases", "readings"} {
		if a, ok := eb[k].([]any); !ok || len(a) != 0 {
			t.Errorf("%s が空の配列でない: %v", k, eb[k])
		}
	}
	e.sql(`INSERT INTO readings(book_id,started,finished) VALUES (?,?,NULL)`, empty, "2026-01-01")
	_, eb, _ = e.do("GET", "/api/books/"+itoa(empty), "")
	rs2, _ := eb["readings"].([]any)
	if len(rs2) != 1 {
		t.Fatalf("読んだ記録が返らない: %v", eb)
	}
	if ns, ok := rs2[0].(map[string]any)["notes"].([]any); !ok || len(ns) != 0 {
		t.Errorf("notes が空の配列でない: %v", eb)
	}
}

// AC-0001-07
func TestAC_0001_07_記録の無い本は消せる(t *testing.T) {
	e := newEnv(t)
	id := e.newBook("T", "A", "")
	if code, _, _ := e.do("DELETE", "/api/books/"+itoa(id), ""); code != 204 {
		t.Fatal(code)
	}
	if code, _, _ := e.do("GET", "/api/books/"+itoa(id), ""); code != 404 {
		t.Fatal(code)
	}
}

// AC-0001-08
func TestAC_0001_08_記録のある本は消せない(t *testing.T) {
	e := newEnv(t)
	a := e.newBook("A", "a", "")
	b := e.newBook("B", "b", "")
	e.sql(`INSERT INTO purchases(book_id,date,place,price) VALUES (?,?,?,?)`, a, "2026-03-10", "店", 0)
	e.sql(`INSERT INTO readings(book_id,started,finished) VALUES (?,?,NULL)`, b, "2026-04-01")
	for _, id := range []int{a, b} {
		if code, _, _ := e.do("DELETE", "/api/books/"+itoa(id), ""); code != 409 {
			t.Errorf("id=%d → %d", id, code)
		}
		code, got, _ := e.do("GET", "/api/books/"+itoa(id), "")
		if code != 200 {
			t.Errorf("本が消えた id=%d", id)
			continue
		}
		want := map[int][2]int{a: {1, 0}, b: {0, 1}}[id]
		if len(got["purchases"].([]any)) != want[0] || len(got["readings"].([]any)) != want[1] {
			t.Errorf("記録が残っていない id=%d: %v", id, got)
		}
	}
}

// AC-0001-09
func TestAC_0001_09_無い本は404(t *testing.T) {
	e := newEnv(t)
	for _, m := range []string{"GET", "DELETE"} {
		if code, _, _ := e.do(m, "/api/books/9999", ""); code != 404 {
			t.Errorf("%s → %d", m, code)
		}
	}
}

// AC-0001-10
func TestAC_0001_10_ISBNを13桁にそろえる(t *testing.T) {
	e := newEnv(t)
	for _, isbn := range []string{"4-00-310101-4", "978-4-00-310101-8", "978 4 00 310101 8", "9784003101018"} {
		code, b, _ := e.do("POST", "/api/books", `{"title":"T","author":"A","isbn":"`+isbn+`"}`)
		if code != 201 || b["isbn"] != "9784003101018" {
			t.Errorf("%s → %d %v", isbn, code, b["isbn"])
			continue
		}
		_, got, _ := e.do("GET", "/api/books/"+itoa(int(b["id"].(float64))), "")
		if got["isbn"] != "9784003101018" {
			t.Errorf("%s の保存 %v", isbn, got["isbn"])
		}
	}
}

// AC-0001-11
func TestAC_0001_11_正しくないISBNは受け付けない(t *testing.T) {
	e := newEnv(t)
	for _, isbn := range []string{`"9784003101019"`, `"4003101015"`, `"978400310101"`, `"97840031010180"`, `"abc"`, `9784003101018`} {
		if code, _, _ := e.do("POST", "/api/books", `{"title":"T","author":"A","isbn":`+isbn+`}`); code != 400 {
			t.Errorf("%s → %d", isbn, code)
		}
	}
	if e.count() != 0 {
		t.Fatal("一覧が空でない")
	}
}

// AC-0001-12
func TestAC_0001_12_ISBNがnullか空文字は無いものとする(t *testing.T) {
	e := newEnv(t)
	for _, body := range []string{`{"title":"T","author":"A","isbn":null}`, `{"title":"T","author":"A","isbn":""}`} {
		code, b, _ := e.do("POST", "/api/books", body)
		if code != 201 || b["isbn"] != "" {
			t.Errorf("%s → %d %v", body, code, b)
		}
	}
}

// AC-0001-13
func TestAC_0001_13_空白だけは空とみなし前後の空白は残す(t *testing.T) {
	e := newEnv(t)
	for _, body := range []string{
		`{"title":" \t","author":"A"}`, `{"title":"　","author":"A"}`, `{"title":"T","author":"  "}`, `{"title":123,"author":"A"}`, `{"title":"T","author":123}`,
	} {
		if code, _, _ := e.do("POST", "/api/books", body); code != 400 {
			t.Errorf("%s → %d", body, code)
		}
	}
	code, b, _ := e.do("POST", "/api/books", `{"title":" 吾輩は猫である ","author":"夏目漱石"}`)
	if code != 201 || b["title"] != " 吾輩は猫である " {
		t.Fatalf("%d %v", code, b)
	}
	if _, got, _ := e.do("GET", "/api/books/"+itoa(int(b["id"].(float64))), ""); got["title"] != " 吾輩は猫である " {
		t.Fatalf("保存後の題名 %v", got["title"])
	}
	if e.count() != 1 {
		t.Fatal("400 のものが登録された")
	}
}

// AC-0001-14
func TestAC_0001_14_壊れた入力は400(t *testing.T) {
	e := newEnv(t)
	for _, body := range []string{`{"title":`, ``, `[]`, `null`, `{"title":"T","author":"A"} xxx`} {
		if code, _, _ := e.do("POST", "/api/books", body); code != 400 {
			t.Errorf("%q → %d", body, code)
		}
	}
	if e.count() != 0 {
		t.Fatal("一覧が空でない")
	}
}

// AC-0001-15
func TestAC_0001_15_数でないidは404(t *testing.T) {
	e := newEnv(t)
	e.newBook("T", "A", "")
	for _, m := range []string{"GET", "DELETE"} {
		for _, id := range []string{"abc", "+1"} {
			if code, _, _ := e.do(m, "/api/books/"+id, ""); code != 404 {
				t.Errorf("%s %s → %d", m, id, code)
			}
		}
	}
	if e.count() != 1 {
		t.Fatal("本が消えた")
	}
}

// AC-0001-16
func TestAC_0001_16_末尾がXのISBN10(t *testing.T) {
	e := newEnv(t)
	for _, isbn := range []string{"080442957X", "0-8044-2957-x"} {
		code, b, _ := e.do("POST", "/api/books", `{"title":"T","author":"A","isbn":"`+isbn+`"}`)
		if code != 201 || b["isbn"] != "9780804429573" {
			t.Errorf("%s → %d %v", isbn, code, b["isbn"])
		}
	}
	if code, _, _ := e.do("POST", "/api/books", `{"title":"T","author":"A","isbn":"080442958X"}`); code != 400 {
		t.Errorf("チェックディジット違い → %d", code)
	}
}

// AC-0001-17
func TestAC_0001_17_空白だけやタブや全角空白のISBNは受け付けない(t *testing.T) {
	e := newEnv(t)
	for _, isbn := range []string{`" "`, `"\t"`, `"　"`, `"\t978-4-00-310101-8\t"`} {
		if code, _, _ := e.do("POST", "/api/books", `{"title":"T","author":"A","isbn":`+isbn+`}`); code != 400 {
			t.Errorf("%s → %d", isbn, code)
		}
	}
	if e.count() != 0 {
		t.Fatal("一覧が空でない")
	}
}

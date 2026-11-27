package infrastructure

import (
	"encoding/json"
	"fmt"
	"strings"
	"testing"
)

func (e *testEnv) postPurchaseRaw(bookID string, body string) (int, []byte) {
	e.t.Helper()
	return e.do("POST", "/api/books/"+bookID+"/purchases", body)
}

func (e *testEnv) postPurchase(bookID int64, date, place string, price int) (int, map[string]any) {
	e.t.Helper()
	body := fmt.Sprintf(`{"date":%q,"place":%q,"price":%d}`, date, place, price)
	code, raw := e.postPurchaseRaw(itoa(bookID), body)
	var m map[string]any
	_ = json.Unmarshal(raw, &m)
	return code, m
}

func (e *testEnv) purchaseCount(bookID int64) int {
	e.t.Helper()
	var n int
	if err := e.db.QueryRow(`SELECT COUNT(*) FROM purchases WHERE book_id = ?`, bookID).Scan(&n); err != nil {
		e.t.Fatal(err)
	}
	return n
}

// 買った記録を送って、400（invalid_input）で断られ、記録が増えないことを確かめる
func (e *testEnv) expectPurchaseRejected(bookID int64, body string) {
	e.t.Helper()
	before := e.purchaseCount(bookID)
	code, raw := e.postPurchaseRaw(itoa(bookID), body)
	if code != 400 || errorCode(raw) != "invalid_input" {
		e.t.Errorf("body=%s: 400 invalid_input のはずが %d %s", body, code, raw)
	}
	if after := e.purchaseCount(bookID); after != before {
		e.t.Errorf("body=%s: 買った記録が増えた %d -> %d", body, before, after)
	}
}

func (e *testEnv) purchasesOf(bookID int64) []map[string]any {
	e.t.Helper()
	_, body := e.do("GET", "/api/books/"+itoa(bookID), "")
	var m struct {
		Purchases []map[string]any `json:"purchases"`
	}
	if err := json.Unmarshal(body, &m); err != nil {
		e.t.Fatal(err)
	}
	return m.Purchases
}

// AC-0002-01
func TestAC_0002_01_買った記録を残す(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	code, m := e.postPurchase(id, "2026-03-05", "神保町の古書店", 1200)
	if code != 201 {
		t.Fatalf("201 のはずが %d: %v", code, m)
	}
	pid, ok := m["id"].(float64)
	if !ok || pid < 1 || pid != float64(int64(pid)) {
		t.Errorf("id が正の整数でない: %v", m["id"])
	}
	if ps := e.purchasesOf(id); len(ps) != 1 || ps[0]["id"] != m["id"] || ps[0]["place"] != "神保町の古書店" {
		t.Errorf("本の詳細に出ない: %v", ps)
	}
	if int64(m["book_id"].(float64)) != id || m["date"] != "2026-03-05" || m["place"] != "神保町の古書店" || m["price"] != float64(1200) {
		t.Errorf("値が送ったとおりでない: %v", m)
	}
}

// AC-0002-02
func TestAC_0002_02_同じ本の買った記録は何件でもよい(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	if code, _ := e.postPurchase(id, "2026-03-05", "店 A", 1200); code != 201 {
		t.Fatalf("1 件目は 201 のはずが %d", code)
	}
	if code, _ := e.postPurchase(id, "2026-05-01", "店 B", 900); code != 201 {
		t.Fatalf("201 のはずが %d", code)
	}
	if n := e.purchaseCount(id); n != 2 {
		t.Errorf("2 件のはずが %d", n)
	}
}

// AC-0002-03
func TestAC_0002_03_金額0を受け付ける(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	code, m := e.postPurchase(id, "2026-03-05", "もらった", 0)
	if code != 201 || m["price"] != float64(0) {
		t.Errorf("code=%d %v", code, m)
	}
}

// AC-0002-04
func TestAC_0002_04_未来の日付を受け付ける(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	if code, _ := e.postPurchase(id, "2999-01-01", "店", 100); code != 201 {
		t.Errorf("201 のはずが %d", code)
	}
}

// AC-0002-05
func TestAC_0002_05_年の両端の日付を受け付ける(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	for _, d := range []string{"0001-01-01", "9999-12-31"} {
		if code, m := e.postPurchase(id, d, "店", 100); code != 201 || m["date"] != d {
			t.Errorf("%s: code=%d %v", d, code, m)
		}
	}
}

// AC-0002-06
func TestAC_0002_06_金額の上限を受け付ける(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	if code, m := e.postPurchase(id, "2026-03-05", "店", 100000000); code != 201 || m["price"] != float64(100000000) {
		t.Errorf("201 と 100000000 のはずが %d %v", code, m["price"])
	}
}

// AC-0002-07
func TestAC_0002_07_負の金額は断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.expectPurchaseRejected(id, `{"date":"2026-03-05","place":"店","price":-1}`)
}

// AC-0002-08
func TestAC_0002_08_上限を超える金額は断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.expectPurchaseRejected(id, `{"date":"2026-03-05","place":"店","price":100000001}`)
	e.expectPurchaseRejected(id, `{"date":"2026-03-05","place":"店","price":99999999999999999999}`)
}

// AC-0002-09
func TestAC_0002_09_整数でない金額は断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	for _, p := range []string{`1200.5`, `"1200"`, `null`, `1e3`, `1200.0`, `true`} {
		e.expectPurchaseRejected(id, `{"date":"2026-03-05","place":"店","price":`+p+`}`)
	}
	e.expectPurchaseRejected(id, `{"date":"2026-03-05","place":"店"}`)
}

// AC-0002-10
func TestAC_0002_10_暦に無い日付は断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.expectPurchaseRejected(id, `{"date":"2026-02-30","place":"店","price":100}`)
}

// AC-0002-11
func TestAC_0002_11_形や範囲が違う日付は断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	for _, d := range []string{"2026/03/05", "2026-3-5", "0000-01-01", "2026-03-05T00:00:00Z", " 2026-03-05", "2026-03-05 ", "２０２６-03-05"} {
		e.expectPurchaseRejected(id, `{"date":`+jsonString(d)+`,"place":"店","price":100}`)
	}
}

// AC-0002-12
func TestAC_0002_12_日付が無いかnullなら断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.expectPurchaseRejected(id, `{"place":"店","price":100}`)
	e.expectPurchaseRejected(id, `{"date":null,"place":"店","price":100}`)
}

// AC-0002-13
func TestAC_0002_13_場所が正しくなければ断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.expectPurchaseRejected(id, `{"date":"2026-03-05","place":"","price":100}`)
	e.expectPurchaseRejected(id, `{"date":"2026-03-05","place":"   ","price":100}`)
	e.expectPurchaseRejected(id, `{"date":"2026-03-05","place":`+jsonString(strings.Repeat("あ", 201))+`,"price":100}`)
	e.expectPurchaseRejected(id, `{"date":"2026-03-05","price":100}`)
	// 200 文字ちょうどは受け付ける
	if code, _ := e.postPurchase(id, "2026-03-05", strings.Repeat("あ", 200), 100); code != 201 {
		t.Errorf("200 文字は 201 のはずが %d", code)
	}
}

// AC-0002-13（補足）：場所は前後の空白を除いて保存し、除いた後の長さで調べる
func TestAC_0002_13_場所の前後の空白(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	code, m := e.postPurchase(id, "2026-03-05", "  店  ", 100)
	if code != 201 || m["place"] != "店" {
		t.Errorf("trim した「店」のはずが %d %v", code, m["place"])
	}
	if code, _ := e.postPurchase(id, "2026-03-05", " "+strings.Repeat("あ", 200)+" ", 100); code != 201 {
		t.Errorf("空白を除いて 200 文字なら 201 のはずが %d", code)
	}
}

// AC-0002-09（補足）：JSON の整数表記だけを金額として読む。-0 は 0
func TestAC_0002_09_マイナスゼロは0(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	code, raw := e.postPurchaseRaw(itoa(id), `{"date":"2026-03-05","place":"店","price":-0}`)
	var m map[string]any
	_ = json.Unmarshal(raw, &m)
	if code != 201 || m["price"] != float64(0) {
		t.Errorf("code=%d %s", code, raw)
	}
}

// AC-0002-09（補足）：本文の後ろに余計なデータがあれば断る
func TestAC_0002_09_本文の後ろの余計なデータは断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.expectPurchaseRejected(id, `{"date":"2026-03-05","place":"店","price":100} xyz`)
	e.expectPurchaseRejected(id, `{"date":"2026-03-05","place":"店","price":100}{"price":1}`)
}

// AC-0002-14
func TestAC_0002_14_無い本や整数でないidは404(t *testing.T) {
	e := newTestEnv(t)
	for _, id := range []string{"999", "abc", "+1", "001"} {
		code, raw := e.postPurchaseRaw(id, `{"date":"2026-03-05","place":"店","price":100}`)
		if code != 404 || errorCode(raw) != "not_found" {
			t.Errorf("id=%s: code=%d %s", id, code, raw)
		}
	}
	// 本が無いときは、入力が正しくなくても 404（指すものが無いことを先に伝える）
	if code, _ := e.postPurchaseRaw("999", `{}`); code != 404 {
		t.Errorf("404 のはずが %d", code)
	}
	var n int
	e.db.QueryRow(`SELECT COUNT(*) FROM purchases`).Scan(&n)
	if n != 0 {
		t.Errorf("買った記録が増えた: %d", n)
	}
}

// AC-0002-15
func TestAC_0002_15_買った記録は買った日の古い順(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.postPurchase(id, "2026-05-01", "店 B", 900)
	e.postPurchase(id, "2026-03-05", "店 A", 1200)
	ps := e.purchasesOf(id)
	if len(ps) != 2 || ps[0]["date"] != "2026-03-05" || ps[1]["date"] != "2026-05-01" {
		t.Errorf("古い順のはず: %v", ps)
	}
}

// AC-0002-16
func TestAC_0002_16_同じ日は送った順(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	// 場所の辞書順・金額の大小の逆に送って、送った順で返ることを確かめる。別の日の記録も混ぜる
	e.postPurchase(id, "2026-03-05", "B 店", 900)
	e.postPurchase(id, "2026-03-04", "C 店", 500)
	e.postPurchase(id, "2026-03-05", "A 店", 100)
	ps := e.purchasesOf(id)
	if len(ps) != 3 || ps[0]["place"] != "C 店" || ps[1]["place"] != "B 店" || ps[2]["place"] != "A 店" {
		t.Errorf("C 店、B 店、A 店 の順のはず: %v", ps)
	}
}

// AC-0002-17
func TestAC_0002_17_買った記録は訂正も削除もできない(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	_, m := e.postPurchase(id, "2026-03-05", "店", 100)
	pid := itoa(int64(m["id"].(float64)))
	base := "/api/books/" + itoa(id) + "/purchases"
	for _, c := range []struct{ method, path, body string }{
		{"PUT", base + "/" + pid, `{"date":"2026-03-06","place":"X","price":1}`},
		{"PATCH", base + "/" + pid, `{"price":1}`},
		{"DELETE", base + "/" + pid, ""},
		{"DELETE", base, ""},
		{"PUT", base, `{"date":"2026-03-06","place":"X","price":1}`},
	} {
		code, _ := e.do(c.method, c.path, c.body)
		if code != 404 && code != 405 {
			t.Errorf("%s %s: 404 か 405 のはずが %d", c.method, c.path, code)
		}
	}
	if n := e.purchaseCount(id); n != 1 {
		t.Errorf("買った記録は 1 件のままのはずが %d", n)
	}
	ps := e.purchasesOf(id)
	if len(ps) != 1 || ps[0]["date"] != "2026-03-05" || ps[0]["place"] != "店" || ps[0]["price"] != float64(100) {
		t.Errorf("買った記録が変わった: %v", ps)
	}
}

func jsonString(s string) string {
	b, _ := json.Marshal(s)
	return string(b)
}

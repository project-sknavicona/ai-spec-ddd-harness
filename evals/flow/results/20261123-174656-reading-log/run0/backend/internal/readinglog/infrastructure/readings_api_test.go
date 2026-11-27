package infrastructure

import (
	"encoding/json"
	"strings"
	"testing"
)

type readingView struct {
	ID       int64   `json:"id"`
	BookID   int64   `json:"book_id"`
	Started  string  `json:"started"`
	Finished *string `json:"finished"`
	Notes    []struct {
		ID        int64  `json:"id"`
		ReadingID int64  `json:"reading_id"`
		Text      string `json:"text"`
	} `json:"notes"`
}

func (e *testEnv) postReadingRaw(bookID, body string) (int, []byte) {
	e.t.Helper()
	return e.do("POST", "/api/books/"+bookID+"/readings", body)
}

// 読んだ記録を送って、201 になり、その id を返す
func (e *testEnv) mustReading(bookID int64, started string, finished *string) int64 {
	e.t.Helper()
	body := `{"started":` + jsonString(started)
	if finished != nil {
		body += `,"finished":` + jsonString(*finished)
	}
	body += `}`
	code, raw := e.postReadingRaw(itoa(bookID), body)
	if code != 201 {
		e.t.Fatalf("読んだ記録が 201 でない: %d %s", code, raw)
	}
	var m map[string]any
	_ = json.Unmarshal(raw, &m)
	return int64(m["id"].(float64))
}

func (e *testEnv) readingCount(bookID int64) int {
	e.t.Helper()
	var n int
	if err := e.db.QueryRow(`SELECT COUNT(*) FROM readings WHERE book_id = ?`, bookID).Scan(&n); err != nil {
		e.t.Fatal(err)
	}
	return n
}

func (e *testEnv) noteCount(readingID int64) int {
	e.t.Helper()
	var n int
	if err := e.db.QueryRow(`SELECT COUNT(*) FROM notes WHERE reading_id = ?`, readingID).Scan(&n); err != nil {
		e.t.Fatal(err)
	}
	return n
}

func (e *testEnv) readingsOf(bookID int64) []readingView {
	e.t.Helper()
	_, body := e.do("GET", "/api/books/"+itoa(bookID), "")
	var m struct {
		Readings []readingView `json:"readings"`
	}
	if err := json.Unmarshal(body, &m); err != nil {
		e.t.Fatal(err)
	}
	return m.Readings
}

func (e *testEnv) finishRaw(readingID, body string) (int, []byte) {
	e.t.Helper()
	return e.do("POST", "/api/readings/"+readingID+"/finish", body)
}

func (e *testEnv) noteRaw(readingID, body string) (int, []byte) {
	e.t.Helper()
	return e.do("POST", "/api/readings/"+readingID+"/notes", body)
}

func (e *testEnv) expectReadingRejected(bookID int64, body string) {
	e.t.Helper()
	before := e.readingCount(bookID)
	code, raw := e.postReadingRaw(itoa(bookID), body)
	if code != 400 || errorCode(raw) != "invalid_input" {
		e.t.Errorf("body=%s: 400 invalid_input のはずが %d %s", body, code, raw)
	}
	if after := e.readingCount(bookID); after != before {
		e.t.Errorf("body=%s: 読んだ記録が増えた %d -> %d", body, before, after)
	}
}

func (e *testEnv) finishedOf(bookID, readingID int64) *string {
	e.t.Helper()
	for _, r := range e.readingsOf(bookID) {
		if r.ID == readingID {
			return r.Finished
		}
	}
	e.t.Fatalf("読んだ記録 %d が詳細に無い", readingID)
	return nil
}

func strp(s string) *string { return &s }

// AC-0003-01
func TestAC_0003_01_読んだ記録を残す(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	code, raw := e.postReadingRaw(itoa(id), `{"started":"2026-04-01","finished":"2026-04-10"}`)
	if code != 201 {
		t.Fatalf("201 のはずが %d %s", code, raw)
	}
	var m map[string]any
	_ = json.Unmarshal(raw, &m)
	rid, ok := m["id"].(float64)
	if !ok || rid < 1 || rid != float64(int64(rid)) {
		t.Errorf("id が正の整数でない: %v", m["id"])
	}
	if int64(m["book_id"].(float64)) != id || m["started"] != "2026-04-01" || m["finished"] != "2026-04-10" {
		t.Errorf("値が違う: %v", m)
	}
	if rs := e.readingsOf(id); len(rs) != 1 || rs[0].Started != "2026-04-01" || rs[0].Finished == nil || *rs[0].Finished != "2026-04-10" {
		t.Errorf("詳細に出ない: %+v", rs)
	}
}

// AC-0003-02
func TestAC_0003_02_読み終えた日を省略すると読書中(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	code, raw := e.postReadingRaw(itoa(id), `{"started":"2026-04-01"}`)
	var m map[string]json.RawMessage
	_ = json.Unmarshal(raw, &m)
	if code != 201 || string(m["finished"]) != "null" {
		t.Errorf("code=%d finished=%s", code, m["finished"])
	}
}

// AC-0003-03
func TestAC_0003_03_読み終えた日がnullなら読書中(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	code, raw := e.postReadingRaw(itoa(id), `{"started":"2026-04-01","finished":null}`)
	var m map[string]json.RawMessage
	_ = json.Unmarshal(raw, &m)
	if code != 201 || string(m["finished"]) != "null" {
		t.Errorf("code=%d finished=%s", code, m["finished"])
	}
}

// AC-0003-04
func TestAC_0003_04_同じ本の読んだ記録は何件でもよい(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.mustReading(id, "2026-04-01", nil)
	e.mustReading(id, "2026-06-01", nil)
	if n := e.readingCount(id); n != 2 {
		t.Errorf("2 件のはずが %d", n)
	}
}

// AC-0003-05
func TestAC_0003_05_読み始めと読み終えが同じ日でもよい(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.mustReading(id, "2026-04-01", strp("2026-04-01"))
}

// AC-0003-06
func TestAC_0003_06_読み終えた日が読み始めより前なら断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.expectReadingRejected(id, `{"started":"2026-04-01","finished":"2026-03-31"}`)
}

// AC-0003-07
func TestAC_0003_07_読み始めた日が無いかnullなら断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.expectReadingRejected(id, `{}`)
	e.expectReadingRejected(id, `{"finished":"2026-04-10"}`)
	e.expectReadingRejected(id, `{"started":null}`)
}

// AC-0003-08
func TestAC_0003_08_暦に無い読み始めた日は断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.expectReadingRejected(id, `{"started":"2026-02-30"}`)
}

// AC-0003-09
func TestAC_0003_09_形や範囲が違う読み始めた日は断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.expectReadingRejected(id, `{"started":"2026/04/01"}`)
	e.expectReadingRejected(id, `{"started":"0000-01-01"}`)
	e.expectReadingRejected(id, `{"started":20260401}`)
}

// AC-0003-10
func TestAC_0003_10_正しくない読み終えた日は断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.expectReadingRejected(id, `{"started":"2026-04-01","finished":"2026-04-31"}`)
	e.expectReadingRejected(id, `{"started":"2026-04-01","finished":"2026/04/10"}`)
	e.expectReadingRejected(id, `{"started":"2026-04-01","finished":""}`)
	e.expectReadingRejected(id, `{"started":"2026-04-01","finished":20260410}`)
}

// AC-0003-11
func TestAC_0003_11_無い本や整数でないidへの読んだ記録は404(t *testing.T) {
	e := newTestEnv(t)
	for _, id := range []string{"999", "abc"} {
		code, raw := e.postReadingRaw(id, `{"started":"2026-04-01"}`)
		if code != 404 || errorCode(raw) != "not_found" {
			t.Errorf("id=%s: code=%d %s", id, code, raw)
		}
	}
}

// AC-0003-12
func TestAC_0003_12_読書中の記録に読み終えた日を入れる(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", nil)
	code, raw := e.finishRaw(itoa(rid), `{"finished":"2026-04-20"}`)
	if code != 200 {
		t.Fatalf("200 のはずが %d %s", code, raw)
	}
	var m map[string]any
	_ = json.Unmarshal(raw, &m)
	if int64(m["id"].(float64)) != rid || int64(m["book_id"].(float64)) != id || m["started"] != "2026-04-01" || m["finished"] != "2026-04-20" {
		t.Errorf("返った読んだ記録が違う: %v", m)
	}
	if f := e.finishedOf(id, rid); f == nil || *f != "2026-04-20" {
		t.Errorf("詳細に読み終えた日が出ない: %v", f)
	}
}

// AC-0003-13
func TestAC_0003_13_読み始めと同じ日に読み終えてもよい(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", nil)
	code, raw := e.finishRaw(itoa(rid), `{"finished":"2026-04-01"}`)
	var m map[string]any
	_ = json.Unmarshal(raw, &m)
	if code != 200 || m["finished"] != "2026-04-01" {
		t.Errorf("code=%d %s", code, raw)
	}
}

func (e *testEnv) expectFinishRejected(bookID, readingID int64, body string) {
	e.t.Helper()
	code, raw := e.finishRaw(itoa(readingID), body)
	if code != 400 || errorCode(raw) != "invalid_input" {
		e.t.Errorf("body=%s: 400 invalid_input のはずが %d %s", body, code, raw)
	}
	if f := e.finishedOf(bookID, readingID); f != nil {
		e.t.Errorf("body=%s: finished が入った: %s", body, *f)
	}
}

// AC-0003-14
func TestAC_0003_14_読み始めより前の読み終えた日は断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", nil)
	e.expectFinishRejected(id, rid, `{"finished":"2026-03-31"}`)
}

// AC-0003-15
func TestAC_0003_15_正しくない読み終えた日は断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", nil)
	for _, body := range []string{
		`{}`, `{"finished":null}`, `{"finished":""}`, `{"finished":"2026-02-30"}`,
		`{"finished":"2026/04/20"}`, `{"finished":20260420}`, ``, `{"finished":"2026-04-20"} xyz`,
	} {
		e.expectFinishRejected(id, rid, body)
	}
}

// AC-0003-16
func TestAC_0003_16_読み終えた記録に読み終えた日は入れ直せない(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", strp("2026-04-10"))
	code, raw := e.finishRaw(itoa(rid), `{"finished":"2026-04-20"}`)
	if code != 409 || errorCode(raw) != "conflict" {
		t.Errorf("code=%d %s", code, raw)
	}
	if f := e.finishedOf(id, rid); f == nil || *f != "2026-04-10" {
		t.Errorf("読み終えた日が変わった: %v", f)
	}
}

// AC-0003-17
func TestAC_0003_17_読み終えた記録は日付の検査より先に409(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", strp("2026-04-10"))
	for _, body := range []string{`{"finished":"2026-02-30"}`, `{}`, ``} {
		if code, _ := e.finishRaw(itoa(rid), body); code != 409 {
			t.Errorf("body=%s: 409 のはずが %d", body, code)
		}
	}
	// finish で読み終えた記録に、もう一度入れても 409
	rid2 := e.mustReading(id, "2026-05-01", nil)
	if code, _ := e.finishRaw(itoa(rid2), `{"finished":"2026-05-02"}`); code != 200 {
		t.Fatalf("200 のはずが %d", code)
	}
	if code, _ := e.finishRaw(itoa(rid2), `{"finished":"2026-05-03"}`); code != 409 {
		t.Errorf("2 度目は 409 のはずが %d", code)
	}
	if f := e.finishedOf(id, rid2); f == nil || *f != "2026-05-02" {
		t.Errorf("読み終えた日が変わった: %v", f)
	}
}

// AC-0003-18
func TestAC_0003_18_無い読んだ記録や整数でないidへの読み終えた日は404(t *testing.T) {
	e := newTestEnv(t)
	for _, id := range []string{"999", "abc"} {
		code, raw := e.finishRaw(id, `{"finished":"2026-04-20"}`)
		if code != 404 || errorCode(raw) != "not_found" {
			t.Errorf("id=%s: code=%d %s", id, code, raw)
		}
	}
}

// AC-0003-19
func TestAC_0003_19_読書中の記録に学んだことを足す(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", nil)
	code, raw := e.noteRaw(itoa(rid), `{"text":"主人公の語りが皮肉に満ちている"}`)
	if code != 201 {
		t.Fatalf("201 のはずが %d %s", code, raw)
	}
	var m map[string]any
	_ = json.Unmarshal(raw, &m)
	nid, ok := m["id"].(float64)
	if !ok || nid < 1 || nid != float64(int64(nid)) {
		t.Errorf("id が正の整数でない: %v", m["id"])
	}
	if int64(m["reading_id"].(float64)) != rid || m["text"] != "主人公の語りが皮肉に満ちている" {
		t.Errorf("値が違う: %v", m)
	}
	rs := e.readingsOf(id)
	if len(rs) != 1 || len(rs[0].Notes) != 1 || rs[0].Notes[0].Text != "主人公の語りが皮肉に満ちている" {
		t.Errorf("詳細に出ない: %+v", rs)
	}
}

// AC-0003-20
func TestAC_0003_20_読み終えた記録にも学んだことを足せる(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", strp("2026-04-10"))
	if code, raw := e.noteRaw(itoa(rid), `{"text":"学び"}`); code != 201 {
		t.Errorf("201 のはずが %d %s", code, raw)
	}
	rs := e.readingsOf(id)
	if len(rs) != 1 || len(rs[0].Notes) != 1 || rs[0].Notes[0].Text != "学び" {
		t.Errorf("詳細に出ない: %+v", rs)
	}
	if rs[0].Finished == nil || *rs[0].Finished != "2026-04-10" {
		t.Errorf("読み終えた日が変わった: %v", rs[0].Finished)
	}
}

// AC-0003-21
func TestAC_0003_21_正しくない学んだことは断る(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", nil)
	for _, body := range []string{
		`{"text":""}`, `{"text":"   "}`, `{"text":` + jsonString(strings.Repeat("あ", 5001)) + `}`,
		`{"text":null}`, `{}`, `{"text":123}`,
	} {
		code, raw := e.noteRaw(itoa(rid), body)
		if code != 400 || errorCode(raw) != "invalid_input" {
			t.Errorf("body=%.40s: 400 invalid_input のはずが %d %s", body, code, raw)
		}
		if n := e.noteCount(rid); n != 0 {
			t.Errorf("body=%.40s: 学んだことが増えた %d", body, n)
		}
	}
	// 5000 文字ちょうど、前後の空白を足して 5000 文字になるものは受け付ける
	for _, text := range []string{strings.Repeat("あ", 5000), " " + strings.Repeat("あ", 5000) + " "} {
		if code, _ := e.noteRaw(itoa(rid), `{"text":`+jsonString(text)+`}`); code != 201 {
			t.Errorf("201 のはずが %d", code)
		}
	}
	// 前後の空白を除いて保存する
	_, raw := e.noteRaw(itoa(rid), `{"text":"  学び  "}`)
	var m map[string]any
	_ = json.Unmarshal(raw, &m)
	if m["text"] != "学び" {
		t.Errorf("空白が残っている: %v", m["text"])
	}
}

// AC-0003-22
func TestAC_0003_22_無い読んだ記録や整数でないidへの学んだことは404(t *testing.T) {
	e := newTestEnv(t)
	for _, id := range []string{"999", "abc"} {
		code, raw := e.noteRaw(id, `{"text":"学び"}`)
		if code != 404 || errorCode(raw) != "not_found" {
			t.Errorf("id=%s: code=%d %s", id, code, raw)
		}
	}
	// 読んだ記録が無いときは、入力が正しくなくても 404
	if code, _ := e.noteRaw("999", `{}`); code != 404 {
		t.Errorf("404 のはずが %d", code)
	}
}

// AC-0003-23
func TestAC_0003_23_読んだ記録は読み始めた日の古い順(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.mustReading(id, "2026-06-01", nil)
	e.mustReading(id, "2026-04-01", nil)
	rs := e.readingsOf(id)
	if len(rs) != 2 || rs[0].Started != "2026-04-01" || rs[1].Started != "2026-06-01" {
		t.Errorf("古い順のはず: %+v", rs)
	}
}

// AC-0003-24
func TestAC_0003_24_同じ日の読んだ記録は送った順(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	// 読み終えた日の逆順に送って、読み終えた日ではなく送った順で返ることを確かめる。別の日の記録も混ぜる
	a := e.mustReading(id, "2026-04-01", strp("2026-04-30"))
	c := e.mustReading(id, "2026-03-01", nil)
	b := e.mustReading(id, "2026-04-01", strp("2026-04-05"))
	rs := e.readingsOf(id)
	if len(rs) != 3 || rs[0].ID != c || rs[1].ID != a || rs[2].ID != b {
		t.Errorf("読み始めた日、同じ日は送った順のはず: %+v", rs)
	}
}

// AC-0003-25
func TestAC_0003_25_学んだことは足した順(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", nil)
	other := e.mustReading(id, "2026-05-01", nil)
	e.noteRaw(itoa(rid), `{"text":"B の学び"}`)
	e.noteRaw(itoa(other), `{"text":"別の読書の学び"}`)
	e.noteRaw(itoa(rid), `{"text":"A の学び"}`)
	rs := e.readingsOf(id)
	if len(rs) != 2 || len(rs[0].Notes) != 2 || rs[0].Notes[0].Text != "B の学び" || rs[0].Notes[1].Text != "A の学び" {
		t.Fatalf("足した順のはず: %+v", rs)
	}
	if len(rs[1].Notes) != 1 || rs[1].Notes[0].Text != "別の読書の学び" {
		t.Errorf("別の読書の学びが混ざった: %+v", rs[1].Notes)
	}
}

// AC-0003-26
func TestAC_0003_26_学んだことが無ければ空の配列(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.mustReading(id, "2026-04-01", nil)
	_, body := e.do("GET", "/api/books/"+itoa(id), "")
	var m struct {
		Readings []map[string]json.RawMessage `json:"readings"`
	}
	if err := json.Unmarshal(body, &m); err != nil {
		t.Fatal(err)
	}
	if len(m.Readings) != 1 || string(m.Readings[0]["notes"]) != "[]" {
		t.Errorf("notes は [] のはず: %s", body)
	}
}

// AC-0003-11（補足）：失敗の優先順は、指す本が無ければ 404、入力が正しくなければ 400
func TestAC_0003_11_無い本には入力が正しくなくても404(t *testing.T) {
	e := newTestEnv(t)
	for _, body := range []string{`{}`, `{"started":"2026-02-30"}`, `{"started":"2026-04-01","finished":"2026-03-01"}`, ``} {
		if code, _ := e.postReadingRaw("999", body); code != 404 {
			t.Errorf("body=%s: 404 のはずが %d", body, code)
		}
	}
	var n int
	e.db.QueryRow(`SELECT COUNT(*) FROM readings`).Scan(&n)
	if n != 0 {
		t.Errorf("読んだ記録が増えた: %d", n)
	}
}

// AC-0003-18（補足）：読んだ記録が無ければ、入力が正しくなくても 404
func TestAC_0003_18_無い記録には入力が正しくなくても404(t *testing.T) {
	e := newTestEnv(t)
	for _, body := range []string{`{}`, `{"finished":"2026-02-30"}`, `{"finished":null}`, ``} {
		if code, _ := e.finishRaw("999", body); code != 404 {
			t.Errorf("body=%s: 404 のはずが %d", body, code)
		}
	}
}

// AC-0003-05・06・08・09（補足）：日付の範囲。0001-01-01 と 9999-12-31、未来の日付を受け付け、5 桁の年は断る
func TestAC_0003_09_日付の範囲(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	for _, d := range []string{"0001-01-01", "9999-12-31", "2999-01-01"} {
		e.mustReading(id, d, nil)
		e.mustReading(id, d, strp(d))
	}
	// 読み終えた日の側でも、範囲の両端と未来の日付を受け付ける
	e.mustReading(id, "0001-01-01", strp("9999-12-31"))
	rid := e.mustReading(id, "2026-04-01", nil)
	if code, raw := e.finishRaw(itoa(rid), `{"finished":"9999-12-31"}`); code != 200 {
		t.Errorf("未来の読み終えた日は 200 のはずが %d %s", code, raw)
	}
	e.expectReadingRejected(id, `{"started":"10000-01-01"}`)
	e.expectReadingRejected(id, `{"started":"2026-04-01","finished":"10000-01-01"}`)
	e.expectReadingRejected(id, `{"started":"2026-04-01","finished":"0000-12-31"}`)
	rid2 := e.mustReading(id, "2026-04-01", nil)
	e.expectFinishRejected(id, rid2, `{"finished":"10000-01-01"}`)
	e.expectFinishRejected(id, rid2, `{"finished":"0000-12-31"}`)
}

// AC-0003-21（補足）：空白は全角・改行・タブも除く。長さは文字（コードポイント）の数で数える
func TestAC_0003_21_空白と文字数の数え方(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", nil)
	for _, text := range []string{"\u3000", "\n\t", "\u3000\n \t\u3000"} {
		code, raw := e.noteRaw(itoa(rid), `{"text":`+jsonString(text)+`}`)
		if code != 400 || errorCode(raw) != "invalid_input" {
			t.Errorf("text=%q: 400 のはずが %d %s", text, code, raw)
		}
	}
	emoji5000 := strings.Repeat("😀", 5000)
	if code, _ := e.noteRaw(itoa(rid), `{"text":`+jsonString("\u3000"+emoji5000+"\n")+`}`); code != 201 {
		t.Errorf("絵文字 5000 個（前後に空白）は 201 のはずが %d", code)
	}
	if code, _ := e.noteRaw(itoa(rid), `{"text":`+jsonString(emoji5000+"😀")+`}`); code != 400 {
		t.Errorf("絵文字 5001 個は 400 のはずが %d", code)
	}
}

// AC-0003-27
func TestAC_0003_27_読んだ記録と学んだことは訂正も削除もできない(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	rid := e.mustReading(id, "2026-04-01", nil)
	_, raw := e.noteRaw(itoa(rid), `{"text":"学び"}`)
	var nm map[string]any
	_ = json.Unmarshal(raw, &nm)
	nid := itoa(int64(nm["id"].(float64)))
	r := itoa(rid)
	for _, c := range []struct{ method, path, body string }{
		{"PUT", "/api/readings/" + r, `{"started":"2026-01-01"}`},
		{"PATCH", "/api/readings/" + r, `{"started":"2026-01-01"}`},
		{"DELETE", "/api/readings/" + r, ""},
		{"PUT", "/api/readings/" + r + "/notes/" + nid, `{"text":"X"}`},
		{"PATCH", "/api/readings/" + r + "/notes/" + nid, `{"text":"X"}`},
		{"DELETE", "/api/readings/" + r + "/notes/" + nid, ""},
		{"DELETE", "/api/readings/" + r + "/notes", ""},
		{"PUT", "/api/readings/" + r + "/finish", `{"finished":"2026-04-20"}`},
		{"DELETE", "/api/books/" + itoa(id) + "/readings", ""},
		{"DELETE", "/api/books/" + itoa(id) + "/readings/" + r, ""},
	} {
		code, _ := e.do(c.method, c.path, c.body)
		if code != 404 && code != 405 {
			t.Errorf("%s %s: 404 か 405 のはずが %d", c.method, c.path, code)
		}
	}
	rs := e.readingsOf(id)
	if len(rs) != 1 || rs[0].Started != "2026-04-01" || rs[0].Finished != nil || len(rs[0].Notes) != 1 || rs[0].Notes[0].Text != "学び" {
		t.Errorf("読んだ記録か学んだことが変わった: %+v", rs)
	}
}

// AC-0001-15：詳細に出る読書中の読んだ記録は、finished が null で返る
func TestAC_0001_15_詳細の読書中はfinishedがnull(t *testing.T) {
	e := newTestEnv(t)
	id := e.mustBook("A", "著者", "")
	e.mustReading(id, "2026-04-01", nil)
	_, body := e.do("GET", "/api/books/"+itoa(id), "")
	var m struct {
		Readings []map[string]json.RawMessage `json:"readings"`
	}
	_ = json.Unmarshal(body, &m)
	if len(m.Readings) != 1 || string(m.Readings[0]["finished"]) != "null" {
		t.Errorf("finished は null のはず: %s", body)
	}
}

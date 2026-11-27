package infrastructure

import (
	"encoding/json"
	"net/url"
	"testing"
)

type statsView struct {
	Year             int `json:"year"`
	BooksFinished    int `json:"books_finished"`
	ReadingsFinished int `json:"readings_finished"`
	Spent            int `json:"spent"`
}

func (e *testEnv) stats(year string) (int, statsView, []byte) {
	e.t.Helper()
	code, raw := e.do("GET", "/api/stats/yearly?year="+url.QueryEscape(year), "")
	var s statsView
	if code == 200 {
		if err := json.Unmarshal(raw, &s); err != nil {
			e.t.Fatalf("集計が JSON でない: %s", raw)
		}
	}
	return code, s, raw
}

func (e *testEnv) mustStats(year string) statsView {
	e.t.Helper()
	code, s, raw := e.stats(year)
	if code != 200 {
		e.t.Fatalf("year=%s: 200 のはずが %d %s", year, code, raw)
	}
	return s
}

func (e *testEnv) expectStats(year string, want statsView) {
	e.t.Helper()
	if got := e.mustStats(year); got != want {
		e.t.Errorf("year=%s: %+v のはずが %+v", year, want, got)
	}
}

// AC-0004-01
func TestAC_0004_01_同じ本を同じ年に2回読み終えたら本は1冊回数は2(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.mustReading(a, "2026-01-10", strp("2026-01-20"))
	e.mustReading(a, "2026-03-10", strp("2026-03-20"))
	e.expectStats("2026", statsView{Year: 2026, BooksFinished: 1, ReadingsFinished: 2, Spent: 0})
}

// AC-0004-02
func TestAC_0004_02_別の本は別に数える(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	b := e.mustBook("B", "著者", "")
	e.mustReading(a, "2026-01-10", strp("2026-01-20"))
	e.mustReading(b, "2026-02-10", strp("2026-02-20"))
	e.expectStats("2026", statsView{Year: 2026, BooksFinished: 2, ReadingsFinished: 2})
}

// AC-0004-03
func TestAC_0004_03_年をまたぐ読書は読み終えた日の年に数える(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.mustReading(a, "2025-12-28", strp("2026-01-03"))
	e.expectStats("2026", statsView{Year: 2026, BooksFinished: 1, ReadingsFinished: 1})
	e.expectStats("2025", statsView{Year: 2025})
}

// AC-0004-04
func TestAC_0004_04_年の境は暦日で切る(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.mustReading(a, "2026-12-01", strp("2026-12-31"))
	e.mustReading(a, "2026-12-30", strp("2027-01-01"))
	e.expectStats("2026", statsView{Year: 2026, BooksFinished: 1, ReadingsFinished: 1})
	e.expectStats("2027", statsView{Year: 2027, BooksFinished: 1, ReadingsFinished: 1})
}

// AC-0004-05
func TestAC_0004_05_読書中は数えない(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.mustReading(a, "2026-04-01", nil)
	e.expectStats("2026", statsView{Year: 2026})
}

// AC-0004-06
func TestAC_0004_06_買った金額は買った日の年で数える(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.postPurchase(a, "2026-03-05", "店", 1200)
	e.postPurchase(a, "2026-12-31", "店", 800)
	e.postPurchase(a, "2027-01-01", "店", 500)
	e.expectStats("2026", statsView{Year: 2026, Spent: 2000})
	e.expectStats("2027", statsView{Year: 2027, Spent: 500})
}

// AC-0004-07
func TestAC_0004_07_同じ本の買った記録は合算する(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.postPurchase(a, "2026-03-05", "店", 1000)
	e.postPurchase(a, "2026-06-05", "店", 1500)
	e.expectStats("2026", statsView{Year: 2026, Spent: 2500})
}

// AC-0004-08
func TestAC_0004_08_金額0だけの年の金額は0(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.postPurchase(a, "2026-03-05", "もらった", 0)
	e.expectStats("2026", statsView{Year: 2026})
}

// AC-0004-09
func TestAC_0004_09_記録が無い年はすべて0(t *testing.T) {
	e := newTestEnv(t)
	e.expectStats("2020", statsView{Year: 2020})
}

// AC-0004-10
func TestAC_0004_10_返るJSONの形(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.mustReading(a, "2026-01-10", strp("2026-01-20"))
	e.postPurchase(a, "2026-03-05", "店", 1200)
	_, raw := e.do("GET", "/api/stats/yearly?year=2026", "")
	var m map[string]json.RawMessage
	if err := json.Unmarshal(raw, &m); err != nil {
		t.Fatal(err)
	}
	want := map[string]string{"year": "2026", "books_finished": "1", "readings_finished": "1", "spent": "1200"}
	if len(m) != len(want) {
		t.Errorf("キーは 4 つだけのはず: %s", raw)
	}
	for k, v := range want {
		if string(m[k]) != v {
			t.Errorf("%s は %s のはずが %s", k, v, m[k])
		}
	}
}

// AC-0004-11
func TestAC_0004_11_重複を除くのは年の中だけ(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.mustReading(a, "2025-04-01", strp("2025-04-10"))
	e.mustReading(a, "2026-04-01", strp("2026-04-10"))
	e.expectStats("2025", statsView{Year: 2025, BooksFinished: 1, ReadingsFinished: 1})
	e.expectStats("2026", statsView{Year: 2026, BooksFinished: 1, ReadingsFinished: 1})
}

// AC-0004-12
func TestAC_0004_12_読み終えた記録と読書中の記録が同じ本にある(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.mustReading(a, "2026-01-10", strp("2026-01-20"))
	e.mustReading(a, "2026-06-01", nil)
	e.expectStats("2026", statsView{Year: 2026, BooksFinished: 1, ReadingsFinished: 1})
}

// AC-0004-13
func TestAC_0004_13_買った記録だけの年(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.postPurchase(a, "2026-03-05", "店", 700)
	e.postPurchase(a, "2026-04-05", "店", 300)
	e.expectStats("2026", statsView{Year: 2026, Spent: 1000})
}

// AC-0004-14
func TestAC_0004_14_集計は毎回計算する(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.postPurchase(a, "2026-03-05", "店", 1000)
	e.expectStats("2026", statsView{Year: 2026, Spent: 1000})
	e.postPurchase(a, "2026-04-05", "店", 250)
	e.expectStats("2026", statsView{Year: 2026, Spent: 1250})
}

// AC-0004-15
func TestAC_0004_15_読み終えた日を入れると集計が増える(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	rid := e.mustReading(a, "2026-01-10", nil)
	e.expectStats("2026", statsView{Year: 2026})
	if code, raw := e.finishRaw(itoa(rid), `{"finished":"2026-02-01"}`); code != 200 {
		t.Fatalf("200 のはずが %d %s", code, raw)
	}
	e.expectStats("2026", statsView{Year: 2026, BooksFinished: 1, ReadingsFinished: 1})
}

// AC-0004-16
func TestAC_0004_16_年が無ければ断る(t *testing.T) {
	e := newTestEnv(t)
	code, raw := e.do("GET", "/api/stats/yearly", "")
	if code != 400 || errorCode(raw) != "invalid_input" {
		t.Errorf("code=%d %s", code, raw)
	}
}

// AC-0004-17
func TestAC_0004_17_4桁の数字でない年は断る(t *testing.T) {
	e := newTestEnv(t)
	for _, y := range []string{"abc", "0", "0000", "10000", "999", "+2026", "02026", "2026.0", "", " 2026", "2026 ", "-2026", "２０２６"} {
		code, _, raw := e.stats(y)
		if code != 400 || errorCode(raw) != "invalid_input" {
			t.Errorf("year=%q: 400 invalid_input のはずが %d %s", y, code, raw)
		}
	}
}

// AC-0004-18
func TestAC_0004_18_年の両端(t *testing.T) {
	e := newTestEnv(t)
	a := e.mustBook("A", "著者", "")
	e.postPurchase(a, "0001-01-01", "店", 11)
	e.postPurchase(a, "9999-12-31", "店", 99)
	e.mustReading(a, "0001-01-01", strp("0001-06-01"))
	e.mustReading(a, "9999-01-01", strp("9999-12-31"))
	e.expectStats("0001", statsView{Year: 1, BooksFinished: 1, ReadingsFinished: 1, Spent: 11})
	e.expectStats("9999", statsView{Year: 9999, BooksFinished: 1, ReadingsFinished: 1, Spent: 99})
}

// AC-0004-17（補足）：year を複数指定したら断る（別の年として読まれないようにする）
func TestAC_0004_17_yearを複数指定したら断る(t *testing.T) {
	e := newTestEnv(t)
	for _, q := range []string{"year=2026&year=abc", "year=abc&year=2026", "year=2026&year=2025", "year=2026&year="} {
		code, raw := e.do("GET", "/api/stats/yearly?"+q, "")
		if code != 400 || errorCode(raw) != "invalid_input" {
			t.Errorf("%s: 400 invalid_input のはずが %d %s", q, code, raw)
		}
	}
}

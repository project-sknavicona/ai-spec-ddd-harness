// Package acceptance は API の入口（http.Handler）を返す。
package acceptance

import (
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"strconv"

	"example.com/readinglog/internal/domain"
	"example.com/readinglog/internal/store"
)

// NewHandler は、SQLite のファイル dbPath を使う API の http.Handler を返す。表が無ければ作る。
func NewHandler(dbPath string) (http.Handler, error) {
	st, err := store.Open(dbPath)
	if err != nil {
		return nil, err
	}
	h := &api{st: st}
	mux := http.NewServeMux()
	mux.HandleFunc("POST /api/books", h.createBook)
	mux.HandleFunc("GET /api/books", h.listBooks)
	mux.HandleFunc("GET /api/books/{id}", h.getBook)
	mux.HandleFunc("DELETE /api/books/{id}", h.deleteBook)
	mux.HandleFunc("POST /api/books/{id}/purchases", h.createPurchase)
	mux.HandleFunc("POST /api/books/{id}/readings", h.createReading)
	mux.HandleFunc("PATCH /api/readings/{id}", h.finishReading)
	mux.HandleFunc("POST /api/readings/{id}/notes", h.createNote)
	mux.HandleFunc("GET /api/stats/yearly", h.yearlyStats)
	return mux, nil
}

type api struct{ st *store.Store }

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.WriteHeader(status)
	json.NewEncoder(w).Encode(v)
}

func writeErr(w http.ResponseWriter, status int, msg string) {
	writeJSON(w, status, map[string]string{"error": msg})
}

func fail(w http.ResponseWriter, err error) {
	switch {
	case errors.Is(err, domain.ErrInvalid):
		writeErr(w, http.StatusBadRequest, err.Error())
	case errors.Is(err, store.ErrNotFound):
		writeErr(w, http.StatusNotFound, err.Error())
	case errors.Is(err, store.ErrHasRecords), errors.Is(err, domain.ErrConflict):
		writeErr(w, http.StatusConflict, err.Error())
	default:
		writeErr(w, http.StatusInternalServerError, "内部のエラーです")
	}
}

// pathID は、数でない id を「無い」（ErrNotFound）として返す。
func pathID(r *http.Request) (int64, error) {
	raw := r.PathValue("id")
	for _, c := range raw { // 数字だけ（「+5」のような符号は数でないとする）
		if c < '0' || c > '9' {
			return 0, store.ErrNotFound
		}
	}
	id, err := strconv.ParseInt(raw, 10, 64)
	if err != nil || id < 1 {
		return 0, store.ErrNotFound
	}
	return id, nil
}

// decodeBody は、本文を JSON の object として読む。後ろに余計な文字があるもの、object でないものは ErrInvalid。
// 数は json.Number のまま読む（整数かどうかを、項目ごとに確かめるため）。
func decodeBody(r *http.Request) (map[string]any, error) {
	var m map[string]any
	dec := json.NewDecoder(r.Body)
	dec.UseNumber()
	if err := dec.Decode(&m); err != nil || m == nil {
		return nil, domain.ErrInvalid
	}
	if _, err := dec.Token(); err != io.EOF {
		return nil, domain.ErrInvalid
	}
	return m, nil
}

// intField は、本文の項目を 0 以上の整数として読む。無い・整数でない（小数、指数、文字列）は ErrInvalid。
func intField(m map[string]any, key string) (int64, error) {
	n, ok := m[key].(json.Number)
	if !ok {
		return 0, domain.ErrInvalid
	}
	str := string(n)
	if str != "0" && (str == "" || str[0] == '0') {
		return 0, domain.ErrInvalid
	}
	for _, c := range str {
		if c < '0' || c > '9' {
			return 0, domain.ErrInvalid
		}
	}
	v, err := strconv.ParseInt(str, 10, 64)
	if err != nil {
		return 0, domain.ErrInvalid
	}
	return v, nil
}

// optionalStringField は、本文の項目を文字列として読む。無い・null は nil。文字列でなければ ErrInvalid。
func optionalStringField(m map[string]any, key string) (*string, error) {
	s, ok, err := stringField(m, key)
	if err != nil || !ok {
		return nil, err
	}
	return &s, nil
}

// stringField は、本文の項目を文字列として読む。無い・null は ("", false, nil)。文字列でなければ ErrInvalid。
func stringField(m map[string]any, key string) (string, bool, error) {
	v, ok := m[key]
	if !ok || v == nil {
		return "", false, nil
	}
	s, ok := v.(string)
	if !ok {
		return "", false, domain.ErrInvalid
	}
	return s, true, nil
}

func (a *api) createBook(w http.ResponseWriter, r *http.Request) {
	m, err := decodeBody(r)
	if err != nil {
		fail(w, err)
		return
	}
	title, _, err := stringField(m, "title")
	if err != nil {
		fail(w, err)
		return
	}
	author, _, err := stringField(m, "author")
	if err != nil {
		fail(w, err)
		return
	}
	isbn, _, err := stringField(m, "isbn")
	if err != nil {
		fail(w, err)
		return
	}
	b, err := domain.NewBook(title, author, isbn)
	if err != nil {
		fail(w, err)
		return
	}
	b, err = a.st.CreateBook(b)
	if err != nil {
		fail(w, err)
		return
	}
	writeJSON(w, http.StatusCreated, b)
}

func (a *api) listBooks(w http.ResponseWriter, r *http.Request) {
	books, err := a.st.ListBooks()
	if err != nil {
		fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, books)
}

func (a *api) getBook(w http.ResponseWriter, r *http.Request) {
	id, err := pathID(r)
	if err != nil {
		fail(w, err)
		return
	}
	b, err := a.st.GetBook(id)
	if err != nil {
		fail(w, err)
		return
	}
	purchases, err := a.st.Purchases(id)
	if err != nil {
		fail(w, err)
		return
	}
	readings, err := a.st.Readings(id)
	if err != nil {
		fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, struct {
		domain.Book
		Purchases []domain.Purchase    `json:"purchases"`
		Readings  []domain.ReadingView `json:"readings"`
	}{b, purchases, readings})
}

func (a *api) deleteBook(w http.ResponseWriter, r *http.Request) {
	id, err := pathID(r)
	if err != nil {
		fail(w, err)
		return
	}
	if err := a.st.DeleteBook(id); err != nil {
		fail(w, err)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

// createPurchase は、本が無ければ、本文の中身にかかわらず 404 を先に返す。
func (a *api) createPurchase(w http.ResponseWriter, r *http.Request) {
	id, err := pathID(r)
	if err != nil {
		fail(w, err)
		return
	}
	if _, err := a.st.GetBook(id); err != nil {
		fail(w, err)
		return
	}
	m, err := decodeBody(r)
	if err != nil {
		fail(w, err)
		return
	}
	date, _, err := stringField(m, "date")
	if err != nil {
		fail(w, err)
		return
	}
	place, _, err := stringField(m, "place")
	if err != nil {
		fail(w, err)
		return
	}
	price, err := intField(m, "price")
	if err != nil {
		fail(w, err)
		return
	}
	p, err := domain.NewPurchase(id, date, place, price)
	if err != nil {
		fail(w, err)
		return
	}
	p, err = a.st.CreatePurchase(p)
	if err != nil {
		fail(w, err)
		return
	}
	writeJSON(w, http.StatusCreated, p)
}

// createReading は、本が無ければ、本文の中身にかかわらず 404 を先に返す。
func (a *api) createReading(w http.ResponseWriter, r *http.Request) {
	id, err := pathID(r)
	if err != nil {
		fail(w, err)
		return
	}
	if _, err := a.st.GetBook(id); err != nil {
		fail(w, err)
		return
	}
	m, err := decodeBody(r)
	if err != nil {
		fail(w, err)
		return
	}
	started, _, err := stringField(m, "started")
	if err != nil {
		fail(w, err)
		return
	}
	finished, err := optionalStringField(m, "finished")
	if err != nil {
		fail(w, err)
		return
	}
	rd, err := domain.NewReading(id, started, finished)
	if err != nil {
		fail(w, err)
		return
	}
	rd, err = a.st.CreateReading(rd)
	if err != nil {
		fail(w, err)
		return
	}
	writeJSON(w, http.StatusCreated, rd)
}

// finishReading は、読み終えた日の入力専用。読んだ記録が無ければ 404、すでに入っていれば（本文が何でも）409 を先に返す。
func (a *api) finishReading(w http.ResponseWriter, r *http.Request) {
	id, err := pathID(r)
	if err != nil {
		fail(w, err)
		return
	}
	rd, err := a.st.GetReading(id)
	if err != nil {
		fail(w, err)
		return
	}
	if rd.Finished != nil {
		fail(w, domain.ErrConflict)
		return
	}
	m, err := decodeBody(r)
	if err != nil {
		fail(w, err)
		return
	}
	finished, err := optionalStringField(m, "finished")
	if err != nil {
		fail(w, err)
		return
	}
	rd, err = rd.Finish(finished)
	if err != nil {
		fail(w, err)
		return
	}
	if err := a.st.SetFinished(id, *rd.Finished); err != nil {
		fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, rd)
}

// createNote は、読んだ記録が無ければ、本文の中身にかかわらず 404 を先に返す。
func (a *api) createNote(w http.ResponseWriter, r *http.Request) {
	id, err := pathID(r)
	if err != nil {
		fail(w, err)
		return
	}
	if _, err := a.st.GetReading(id); err != nil {
		fail(w, err)
		return
	}
	m, err := decodeBody(r)
	if err != nil {
		fail(w, err)
		return
	}
	text, _, err := stringField(m, "text")
	if err != nil {
		fail(w, err)
		return
	}
	n, err := domain.NewNote(id, text)
	if err != nil {
		fail(w, err)
		return
	}
	n, err = a.st.CreateNote(n)
	if err != nil {
		fail(w, err)
		return
	}
	writeJSON(w, http.StatusCreated, n)
}

func (a *api) yearlyStats(w http.ResponseWriter, r *http.Request) {
	values := r.URL.Query()["year"]
	if len(values) != 1 {
		fail(w, domain.ErrInvalid)
		return
	}
	year, err := domain.ParseYear(values[0])
	if err != nil {
		fail(w, err)
		return
	}
	st, err := a.st.YearlyStats(year)
	if err != nil {
		fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, st)
}

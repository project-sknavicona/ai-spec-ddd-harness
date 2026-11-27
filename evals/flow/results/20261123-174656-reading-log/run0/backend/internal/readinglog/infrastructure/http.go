package infrastructure

import (
	"database/sql"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"strconv"

	"example.com/readinglog/internal/readinglog/application"
	"example.com/readinglog/internal/readinglog/domain"
)

// NewHandler は、読書記録の API の http.Handler を返す。
func NewHandler(db *sql.DB) http.Handler {
	s := &server{
		books:     application.NewBooks(NewSQLiteBooks(db)),
		purchases: application.NewPurchases(NewSQLitePurchases(db)),
		readings:  application.NewReadings(NewSQLiteReadings(db)),
		stats:     application.NewStats(NewSQLiteStats(db)),
	}
	mux := http.NewServeMux()
	mux.HandleFunc("POST /api/books", s.registerBook)
	mux.HandleFunc("GET /api/books", s.listBooks)
	mux.HandleFunc("GET /api/books/{id}", s.getBook)
	mux.HandleFunc("DELETE /api/books/{id}", s.deleteBook)
	mux.HandleFunc("POST /api/books/{id}/purchases", s.recordPurchase)
	mux.HandleFunc("POST /api/books/{id}/readings", s.startReading)
	mux.HandleFunc("POST /api/readings/{id}/finish", s.finishReading)
	mux.HandleFunc("POST /api/readings/{id}/notes", s.addNote)
	mux.HandleFunc("GET /api/stats/yearly", s.yearlyStats)
	return mux
}

type server struct {
	books     *application.Books
	purchases *application.Purchases
	readings  *application.Readings
	stats     *application.Stats
}

type bookJSON struct {
	ID     int64  `json:"id"`
	Title  string `json:"title"`
	Author string `json:"author"`
	ISBN   string `json:"isbn"`
}

type purchaseJSON struct {
	ID     int64  `json:"id"`
	BookID int64  `json:"book_id"`
	Date   string `json:"date"`
	Place  string `json:"place"`
	Price  int64  `json:"price"`
}

func toPurchaseJSON(p domain.Purchase) purchaseJSON {
	return purchaseJSON{ID: p.ID, BookID: p.BookID, Date: string(p.Date), Place: p.Place, Price: int64(p.Price)}
}

type noteJSON struct {
	ID        int64  `json:"id"`
	ReadingID int64  `json:"reading_id"`
	Text      string `json:"text"`
}

// readingCoreJSON は、読んだ記録を作ったとき・読み終えた日を入れたときの応答の形（学んだこと無し）。
type readingCoreJSON struct {
	ID       int64   `json:"id"`
	BookID   int64   `json:"book_id"`
	Started  string  `json:"started"`
	Finished *string `json:"finished"`
}

func toReadingCoreJSON(r domain.Reading) readingCoreJSON {
	out := readingCoreJSON{ID: r.ID, BookID: r.BookID, Started: string(r.Started)}
	if r.Finished != nil {
		f := string(*r.Finished)
		out.Finished = &f
	}
	return out
}

func toNoteJSON(n domain.Note) noteJSON {
	return noteJSON{ID: n.ID, ReadingID: n.ReadingID, Text: n.Text}
}

type readingJSON struct {
	ID       int64      `json:"id"`
	BookID   int64      `json:"book_id"`
	Started  string     `json:"started"`
	Finished *string    `json:"finished"`
	Notes    []noteJSON `json:"notes"`
}

type bookDetailJSON struct {
	bookJSON
	Purchases []purchaseJSON `json:"purchases"`
	Readings  []readingJSON  `json:"readings"`
}

func toBookJSON(b domain.Book) bookJSON {
	return bookJSON{ID: b.ID, Title: b.Title, Author: b.Author, ISBN: string(b.ISBN)}
}

// decodeBody は、本文を JSON として読む。本文の後ろに余計なデータがあれば誤りにする。
func decodeBody(r *http.Request, v any) error {
	dec := json.NewDecoder(r.Body)
	if err := dec.Decode(v); err != nil {
		return err
	}
	if _, err := dec.Token(); err != io.EOF {
		return domain.ErrInvalidInput
	}
	return nil
}

func (s *server) registerBook(w http.ResponseWriter, r *http.Request) {
	var in struct {
		Title  *string `json:"title"`
		Author *string `json:"author"`
		ISBN   *string `json:"isbn"`
	}
	if err := decodeBody(r, &in); err != nil || in.Title == nil || in.Author == nil {
		writeError(w, domain.ErrInvalidInput)
		return
	}
	isbn := ""
	if in.ISBN != nil {
		isbn = *in.ISBN
	}
	b, err := s.books.Register(r.Context(), *in.Title, *in.Author, isbn)
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusCreated, toBookJSON(b))
}

func (s *server) listBooks(w http.ResponseWriter, r *http.Request) {
	books, err := s.books.List(r.Context())
	if err != nil {
		writeError(w, err)
		return
	}
	out := make([]bookJSON, 0, len(books))
	for _, b := range books {
		out = append(out, toBookJSON(b))
	}
	writeJSON(w, http.StatusOK, out)
}

func (s *server) getBook(w http.ResponseWriter, r *http.Request) {
	id, ok := pathID(r)
	if !ok {
		writeError(w, domain.ErrNotFound)
		return
	}
	d, err := s.books.Detail(r.Context(), id)
	if err != nil {
		writeError(w, err)
		return
	}
	out := bookDetailJSON{
		bookJSON:  toBookJSON(d.Book),
		Purchases: make([]purchaseJSON, 0, len(d.Purchases)),
		Readings:  make([]readingJSON, 0, len(d.Readings)),
	}
	for _, p := range d.Purchases {
		out.Purchases = append(out.Purchases, toPurchaseJSON(p))
	}
	for _, rd := range d.Readings {
		core := toReadingCoreJSON(rd)
		rj := readingJSON{ID: core.ID, BookID: core.BookID, Started: core.Started, Finished: core.Finished, Notes: make([]noteJSON, 0, len(rd.Notes))}
		for _, n := range rd.Notes {
			rj.Notes = append(rj.Notes, toNoteJSON(n))
		}
		out.Readings = append(out.Readings, rj)
	}
	writeJSON(w, http.StatusOK, out)
}

func (s *server) deleteBook(w http.ResponseWriter, r *http.Request) {
	id, ok := pathID(r)
	if !ok {
		writeError(w, domain.ErrNotFound)
		return
	}
	if err := s.books.Delete(r.Context(), id); err != nil {
		writeError(w, err)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func (s *server) recordPurchase(w http.ResponseWriter, r *http.Request) {
	bookID, ok := pathID(r)
	if !ok {
		writeError(w, domain.ErrNotFound)
		return
	}
	// 失敗の優先順：指す本が無ければ 404、入力が正しくなければ 400
	exists, err := s.purchases.Exists(r.Context(), bookID)
	if err != nil {
		writeError(w, err)
		return
	}
	if !exists {
		writeError(w, domain.ErrNotFound)
		return
	}
	var in struct {
		Date  *string         `json:"date"`
		Place *string         `json:"place"`
		Price json.RawMessage `json:"price"`
	}
	if err := decodeBody(r, &in); err != nil || in.Date == nil || in.Place == nil {
		writeError(w, domain.ErrInvalidInput)
		return
	}
	price, ok := parseInteger(in.Price)
	if !ok {
		writeError(w, domain.ErrInvalidInput)
		return
	}
	p, err := s.purchases.Record(r.Context(), bookID, *in.Date, *in.Place, price)
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusCreated, toPurchaseJSON(p))
}

func (s *server) startReading(w http.ResponseWriter, r *http.Request) {
	bookID, ok := pathID(r)
	if !ok {
		writeError(w, domain.ErrNotFound)
		return
	}
	// 失敗の優先順：指す本が無ければ 404、入力が正しくなければ 400
	exists, err := s.readings.BookExists(r.Context(), bookID)
	if err != nil {
		writeError(w, err)
		return
	}
	if !exists {
		writeError(w, domain.ErrNotFound)
		return
	}
	var in struct {
		Started  *string         `json:"started"`
		Finished json.RawMessage `json:"finished"`
	}
	if err := decodeBody(r, &in); err != nil || in.Started == nil {
		writeError(w, domain.ErrInvalidInput)
		return
	}
	// finished は、省略か null なら読書中。文字列（日付）以外は 400
	var finished *string
	if len(in.Finished) > 0 && string(in.Finished) != "null" {
		var f string
		if err := json.Unmarshal(in.Finished, &f); err != nil {
			writeError(w, domain.ErrInvalidInput)
			return
		}
		finished = &f
	}
	rd, err := s.readings.Start(r.Context(), bookID, *in.Started, finished)
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusCreated, toReadingCoreJSON(rd))
}

func (s *server) finishReading(w http.ResponseWriter, r *http.Request) {
	id, ok := pathID(r)
	if !ok {
		writeError(w, domain.ErrNotFound)
		return
	}
	// 失敗の優先順：記録が無ければ 404、読み終えた記録なら 409、入力が正しくなければ 400。
	// 本文は、読み終えた記録の 409 を決めたあとに読む。
	var in struct {
		Finished *string `json:"finished"`
	}
	// 本文が正しくないときは、空の日付として扱う（日付の検査で 400 になる）
	finished := ""
	if err := decodeBody(r, &in); err == nil && in.Finished != nil {
		finished = *in.Finished
	}
	rd, err := s.readings.Finish(r.Context(), id, finished)
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusOK, toReadingCoreJSON(rd))
}

func (s *server) addNote(w http.ResponseWriter, r *http.Request) {
	id, ok := pathID(r)
	if !ok {
		writeError(w, domain.ErrNotFound)
		return
	}
	exists, err := s.readings.Exists(r.Context(), id)
	if err != nil {
		writeError(w, err)
		return
	}
	if !exists {
		writeError(w, domain.ErrNotFound)
		return
	}
	var in struct {
		Text *string `json:"text"`
	}
	if err := decodeBody(r, &in); err != nil || in.Text == nil {
		writeError(w, domain.ErrInvalidInput)
		return
	}
	n, err := s.readings.AddNote(r.Context(), id, *in.Text)
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusCreated, toNoteJSON(n))
}

func (s *server) yearlyStats(w http.ResponseWriter, r *http.Request) {
	years := r.URL.Query()["year"]
	if len(years) > 1 {
		writeError(w, domain.ErrInvalidInput)
		return
	}
	year := ""
	if len(years) == 1 {
		year = years[0]
	}
	st, err := s.stats.Yearly(r.Context(), year)
	if err != nil {
		writeError(w, err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]int64{
		"year":              int64(st.Year),
		"books_finished":    int64(st.BooksFinished),
		"readings_finished": int64(st.ReadingsFinished),
		"spent":             int64(st.Spent),
	})
}

// parseInteger は、JSON の整数（-?数字だけ。小数・指数・文字列・null・真偽は不可）を読む。
func parseInteger(raw json.RawMessage) (int64, bool) {
	s := string(raw)
	if s == "" {
		return 0, false
	}
	for i := 0; i < len(s); i++ {
		c := s[i]
		if !(c >= '0' && c <= '9') && !(i == 0 && c == '-' && len(s) > 1) {
			return 0, false
		}
	}
	n, err := strconv.ParseInt(s, 10, 64)
	if err != nil {
		// 桁あふれ（int64 を超える）は、上限を超える金額と同じに扱う
		return 0, false
	}
	return n, true
}

// pathID は、パスの {id} を整数として読む。整数でなければ ok が false（呼び出し側は 404 にする）。
func pathID(r *http.Request) (int64, bool) {
	s := r.PathValue("id")
	id, err := strconv.ParseInt(s, 10, 64)
	// 標準の書き方（符号・先頭ゼロなし）だけを整数の id として読む
	return id, err == nil && id >= 0 && strconv.FormatInt(id, 10) == s
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}

// writeError は、業務の誤りを、状態コードと {"error": コード} にして返す。
func writeError(w http.ResponseWriter, err error) {
	status, code := http.StatusInternalServerError, "internal"
	switch {
	case errors.Is(err, domain.ErrInvalidInput):
		status, code = http.StatusBadRequest, "invalid_input"
	case errors.Is(err, domain.ErrISBNInvalid):
		status, code = http.StatusBadRequest, "isbn_invalid"
	case errors.Is(err, domain.ErrISBNDuplicate):
		status, code = http.StatusBadRequest, "isbn_duplicate"
	case errors.Is(err, domain.ErrNotFound):
		status, code = http.StatusNotFound, "not_found"
	case errors.Is(err, domain.ErrConflict):
		status, code = http.StatusConflict, "conflict"
	}
	writeJSON(w, status, map[string]string{"error": code})
}

// バックエンドの JSON の形。日付は "YYYY-MM-DD" の文字列。
export type Book = { id: number; title: string; author: string; isbn: string }
export type Purchase = { id: number; book_id: number; date: string; place: string; price: number }
export type Note = { id: number; reading_id: number; text: string }
export type Reading = {
  id: number
  book_id: number
  started: string
  finished: string | null
  notes: Note[]
}
export type BookDetail = Book & { purchases: Purchase[]; readings: Reading[] }
export type YearlyStats = {
  year: number
  books_finished: number
  readings_finished: number
  spent: number
}

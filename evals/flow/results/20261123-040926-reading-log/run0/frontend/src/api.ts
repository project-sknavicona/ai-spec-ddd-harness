// バックエンドの JSON の API を呼ぶ。
import { ApiError } from './errors'

export type Book = { id: number; title: string; author: string; isbn: string }
export type Purchase = { id: number; book_id: number; date: string; place: string; price: number }
export type Note = { id: number; reading_id: number; text: string }
export type Reading = { id: number; book_id: number; started: string; finished: string | null; notes: Note[] }
export type BookDetail = Book & { purchases: Purchase[]; readings: Reading[] }
export type YearlyStats = { year: number; books_finished: number; readings_finished: number; spent: number }

async function request<T>(method: string, url: string, body?: unknown): Promise<T> {
  const res = await fetch(url, {
    method,
    headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  if (!res.ok) throw new ApiError(res.status)
  if (res.status === 204) return undefined as T
  return (await res.json()) as T
}

export const listBooks = () => request<Book[]>('GET', '/api/books')
export const getBook = (id: number) => request<BookDetail>('GET', `/api/books/${id}`)
export const createBook = (b: { title: string; author: string; isbn?: string }) => request<Book>('POST', '/api/books', b)
export const deleteBook = (id: number) => request<void>('DELETE', `/api/books/${id}`)
export const addPurchase = (bookId: number, p: { date: string; place: string; price: number | null }) =>
  request<Purchase>('POST', `/api/books/${bookId}/purchases`, p)
export const addReading = (bookId: number, r: { started: string; finished?: string }) =>
  request<Omit<Reading, 'notes'>>('POST', `/api/books/${bookId}/readings`, r)
export const finishReading = (readingId: number, finished: string) =>
  request<Omit<Reading, 'notes'>>('PATCH', `/api/readings/${readingId}`, { finished })
export const addNote = (readingId: number, text: string) => request<Note>('POST', `/api/readings/${readingId}/notes`, { text })
export const yearlyStats = (year: number) => request<YearlyStats>('GET', `/api/stats/yearly?year=${year}`)

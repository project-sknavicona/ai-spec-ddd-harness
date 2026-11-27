export interface Note {
  id: number
  reading_id: number
  text: string
}
export interface Purchase {
  id: number
  book_id: number
  date: string
  place: string
  price: number
}
export interface Reading {
  id: number
  book_id: number
  started: string
  finished: string | null
  notes: Note[]
}
export interface Book {
  id: number
  title: string
  author: string
  isbn: string | null
}
export interface BookDetail extends Book {
  purchases: Purchase[]
  readings: Reading[]
}
export interface YearlyStats {
  year: number
  books_finished: number
  readings_finished: number
  spent: number
}

/** API が断ったときの誤り。message は API が返した日本語の知らせ。 */
export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message)
  }
}

async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  const res = await fetch(path, {
    method,
    headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  const text = await res.text()
  const data = text ? JSON.parse(text) : null
  if (!res.ok) {
    throw new ApiError(res.status, (data && data.error) || '操作できませんでした')
  }
  return data as T
}

export function errorText(e: unknown): string {
  return e instanceof Error ? e.message : '操作できませんでした'
}

export const api = {
  listBooks: () => request<Book[]>('GET', '/api/books'),
  addBook: (b: { title: string; author: string; isbn?: string }) => request<Book>('POST', '/api/books', b),
  getBook: (id: number) => request<BookDetail>('GET', `/api/books/${id}`),
  deleteBook: (id: number) => request<null>('DELETE', `/api/books/${id}`),
  addPurchase: (id: number, p: { date: string; place: string; price: number }) =>
    request<Purchase>('POST', `/api/books/${id}/purchases`, p),
  addReading: (id: number, r: { started: string; finished?: string }) =>
    request<Reading>('POST', `/api/books/${id}/readings`, r),
  finishReading: (id: number, finished: string) => request<Reading>('PATCH', `/api/readings/${id}`, { finished }),
  addNote: (id: number, text: string) => request<Note>('POST', `/api/readings/${id}/notes`, { text }),
  yearly: (year: number) => request<YearlyStats>('GET', `/api/stats/yearly?year=${year}`),
}

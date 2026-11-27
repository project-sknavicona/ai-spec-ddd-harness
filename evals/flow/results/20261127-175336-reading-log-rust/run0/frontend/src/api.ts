// バックエンドの JSON の API を呼ぶ。

export interface Book {
  id: number
  title: string
  author: string
  isbn: string | null
}
export interface Purchase {
  id: number
  book_id: number
  date: string
  place: string
  price: number
}
export interface Note {
  id: number
  reading_id: number
  text: string
}
export interface Reading {
  id: number
  book_id: number
  started: string
  finished: string | null
}
export interface ReadingWithNotes extends Reading {
  notes: Note[]
}
export interface BookDetail extends Book {
  purchases: Purchase[]
  readings: ReadingWithNotes[]
}
export interface YearlyStats {
  year: number
  books_finished: number
  readings_finished: number
  spent: number
}
/** 画面の入力。値段が空なら省く（検証は API に任せる）。 */
export interface PurchaseInput {
  date: string
  place: string
  price?: number
}
export interface ReadingInput {
  started: string
  finished?: string
}

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message)
  }
}

export interface Api {
  listBooks(): Promise<Book[]>
  createBook(title: string, author: string): Promise<Book>
  deleteBook(id: number): Promise<void>
  getBook(id: number): Promise<BookDetail>
  addPurchase(bookId: number, p: PurchaseInput): Promise<Purchase>
  addReading(bookId: number, r: ReadingInput): Promise<Reading>
  finishReading(readingId: number, finished: string): Promise<Reading>
  addNote(readingId: number, text: string): Promise<Note>
  yearly(year: string): Promise<YearlyStats>
}

export function createHttpApi(fetcher: typeof fetch = (...a) => fetch(...a)): Api {
  async function request<T>(method: string, url: string, body?: unknown): Promise<T> {
    const init: RequestInit = { method }
    if (body !== undefined) {
      init.headers = { 'Content-Type': 'application/json' }
      init.body = JSON.stringify(body)
    }
    const res = await fetcher(url, init)
    if (!res.ok) {
      let message = ''
      try {
        message = (await res.json()).error ?? ''
      } catch {
        /* 本文が無いか JSON でない */
      }
      throw new ApiError(res.status, message)
    }
    if (res.status === 204) return undefined as T
    return (await res.json()) as T
  }

  return {
    listBooks: () => request('GET', '/api/books'),
    createBook: (title, author) => request('POST', '/api/books', { title, author }),
    deleteBook: (id) => request('DELETE', `/api/books/${id}`),
    getBook: (id) => request('GET', `/api/books/${id}`),
    addPurchase: (bookId, p) => request('POST', `/api/books/${bookId}/purchases`, p),
    addReading: (bookId, r) => request('POST', `/api/books/${bookId}/readings`, r),
    finishReading: (readingId, finished) => request('PATCH', `/api/readings/${readingId}`, { finished }),
    addNote: (readingId, text) => request('POST', `/api/readings/${readingId}/notes`, { text }),
    yearly: (year) => request('GET', `/api/stats/yearly?year=${encodeURIComponent(year)}`),
  }
}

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
  notes: Note[]
}

export interface BookDetail extends Book {
  purchases: Purchase[]
  readings: Reading[]
}

export class ApiError extends Error {}

/** API を呼ぶ。誤りは、日本語の説明を持つ ApiError にして投げる。 */
async function call<T>(method: string, path: string, body?: unknown): Promise<T> {
  let res: Response
  try {
    res = await fetch(path, {
      method,
      headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch {
    throw new ApiError('サーバーに接続できませんでした')
  }
  if (res.status === 204) return undefined as T
  let data: unknown = null
  try {
    data = await res.json()
  } catch {
    data = null
  }
  if (!res.ok) {
    const message = (data as { error?: unknown } | null)?.error
    throw new ApiError(typeof message === 'string' ? message : '操作できませんでした')
  }
  return data as T
}

export const listBooks = () => call<Book[]>('GET', '/api/books')
export const createBook = (b: { title: string; author: string; isbn?: string }) =>
  call<Book>('POST', '/api/books', b)
export const getBook = (id: number) => call<BookDetail>('GET', `/api/books/${id}`)
export const deleteBook = (id: number) => call<void>('DELETE', `/api/books/${id}`)

/** 入力欄の文字から、買った記録の送る形にする。価格が空なら null にして、API に断らせる。 */
export function purchasePayload(date: string, place: string, priceInput: string | number | null) {
  return { date, place, price: String(priceInput ?? '').trim() === '' ? null : Number(priceInput) }
}

export const createPurchase = (bookId: number, p: ReturnType<typeof purchasePayload>) =>
  call<Purchase>('POST', `/api/books/${bookId}/purchases`, p)

/** 読んだ記録の送る形にする。読み終えた日が空なら、読書中として null にする。 */
export function readingPayload(started: string, finished: string) {
  return { started, finished: finished === '' ? null : finished }
}

export const createReading = (bookId: number, r: ReturnType<typeof readingPayload>) =>
  call<Reading>('POST', `/api/books/${bookId}/readings`, r)

export const createNote = (readingId: number, text: string) =>
  call<Note>('POST', `/api/readings/${readingId}/notes`, { text })

export interface YearlyStats {
  year: number
  books_finished: number
  readings_finished: number
  spent: number
}

/** 年の入力欄の値（空もありうる）から、その年の集計を取る。年の検査は API がする。 */
export const getYearlyStats = (yearInput: string | number | null) =>
  call<YearlyStats>('GET', `/api/stats/yearly?year=${encodeURIComponent(String(yearInput ?? ''))}`)

import type { Book, BookDetail, YearlyStats } from './types'

// API の失敗。status が 0 なら、通信そのものの失敗。code は本文の {"error": ...}。
export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
  ) {
    super(`API error ${status} ${code}`)
  }
}

async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  let res: Response
  try {
    res = await fetch(path, {
      method,
      headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch {
    throw new ApiError(0, 'network')
  }
  if (res.status === 204) return undefined as T
  let json: unknown
  let parsed = true
  try {
    json = await res.json()
  } catch {
    parsed = false
  }
  if (!res.ok) {
    const code = (json as { error?: string } | undefined)?.error ?? 'unknown'
    throw new ApiError(res.status, code)
  }
  // 成功なのに本文が JSON でないときは、読めない応答として、通信の失敗と同じに扱う
  if (!parsed) throw new ApiError(0, 'invalid_response')
  return json as T
}

export const listBooks = () => request<Book[]>('GET', '/api/books')

// isbn が空なら、本文に含めない
export const registerBook = (title: string, author: string, isbn: string) =>
  request<Book>('POST', '/api/books', isbn === '' ? { title, author } : { title, author, isbn })

export const getBook = (id: number) => request<BookDetail>('GET', `/api/books/${id}`)
export const deleteBook = (id: number) => request<void>('DELETE', `/api/books/${id}`)

// 金額が空のときは price を送らず、API の 400 に任せる
export const addPurchase = (bookId: number, date: string, place: string, price: number | undefined) =>
  request<unknown>('POST', `/api/books/${bookId}/purchases`, price === undefined ? { date, place } : { date, place, price })

export const addReading = (bookId: number, started: string) =>
  request<unknown>('POST', `/api/books/${bookId}/readings`, { started })

export const finishReading = (readingId: number, finished: string) =>
  request<unknown>('POST', `/api/readings/${readingId}/finish`, { finished })

export const addNote = (readingId: number, text: string) =>
  request<unknown>('POST', `/api/readings/${readingId}/notes`, { text })

export const yearlyStats = (year: string) =>
  request<YearlyStats>('GET', `/api/stats/yearly?year=${encodeURIComponent(year)}`)

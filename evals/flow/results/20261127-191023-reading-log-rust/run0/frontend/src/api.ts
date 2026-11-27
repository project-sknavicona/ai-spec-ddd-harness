export type Book = { id: number; title: string; author: string; isbn: string | null }
export type Note = { id: number; reading_id: number; text: string }
export type Purchase = { id: number; book_id: number; date: string; place: string | null; price: number }
export type Reading = { id: number; book_id: number; started: string; finished: string | null; notes: Note[] }
export type YearlyStats = { year: number; books_finished: number; readings_finished: number; spent: number }
export type BookDetail = Book & { purchases: Purchase[]; readings: Reading[] }

export const NETWORK_ERROR = '通信に失敗しました。もう一度お試しください。'

/** 利用者に見せてよい日本語の理由を持つ誤り */
export class ApiError extends Error {}

async function request<T>(method: string, path: string, body?: unknown, expectBody = true): Promise<T> {
  let res: Response
  try {
    res = await fetch(path, {
      method,
      headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch {
    throw new ApiError(NETWORK_ERROR)
  }
  let text = ''
  try {
    text = await res.text()
  } catch {
    throw new ApiError(NETWORK_ERROR)
  }
  let data: any = undefined
  if (text !== '') {
    try {
      data = JSON.parse(text)
    } catch {
      throw new ApiError(NETWORK_ERROR)
    }
  }
  if (!res.ok) {
    throw new ApiError(typeof data?.error === 'string' ? data.error : NETWORK_ERROR)
  }
  // 成功なのに本文が読めない・空のときも、読めない応答として扱う（画面を落とさないため）
  if (expectBody && data === undefined) {
    throw new ApiError(NETWORK_ERROR)
  }
  return data as T
}

export const api = {
  listBooks: () => request<Book[]>('GET', '/api/books'),
  createBook: (b: { title: string; author: string; isbn?: string }) => request<Book>('POST', '/api/books', b),
  getBook: (id: number) => request<BookDetail>('GET', `/api/books/${id}`),
  createPurchase: (bookId: number, p: { date?: string; place?: string; price?: number }) =>
    request<Purchase>('POST', `/api/books/${bookId}/purchases`, p),
  createReading: (bookId: number, r: { started?: string; finished?: string }) =>
    request<Reading>('POST', `/api/books/${bookId}/readings`, r),
  finishReading: (readingId: number, finished?: string) =>
    request<Reading>('PATCH', `/api/readings/${readingId}`, finished === undefined ? {} : { finished }),
  createNote: (readingId: number, text: string) =>
    request<Note>('POST', `/api/readings/${readingId}/notes`, { text }),
  yearlyStats: (year?: number) =>
    request<YearlyStats>('GET', year === undefined ? '/api/stats/yearly' : `/api/stats/yearly?year=${year}`),
  deleteBook: (id: number) => request<void>('DELETE', `/api/books/${id}`, undefined, false),
}

export function messageOf(e: unknown): string {
  return e instanceof ApiError ? e.message : NETWORK_ERROR
}

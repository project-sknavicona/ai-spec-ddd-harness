import { vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { ApiError, type Api } from '../src/api'

/** API の偽物。呼ばれた引数を記録する。 */
export function fakeApi(overrides: Partial<Api> = {}): Api {
  return {
    listBooks: vi.fn(async () => []),
    createBook: vi.fn(async (title: string, author: string) => ({ id: 1, title, author, isbn: null })),
    deleteBook: vi.fn(async () => undefined),
    getBook: vi.fn(async (id: number) => ({ id, title: 'T', author: 'A', isbn: null, purchases: [], readings: [] })),
    addPurchase: vi.fn(async (bookId, p) => ({ id: 1, book_id: bookId, date: p.date, place: p.place, price: p.price ?? 0 })),
    addReading: vi.fn(async (bookId, r) => ({ id: 1, book_id: bookId, started: r.started, finished: r.finished ?? null })),
    finishReading: vi.fn(async (id, finished) => ({ id, book_id: 1, started: '2026-01-01', finished })),
    addNote: vi.fn(async (readingId, text) => ({ id: 1, reading_id: readingId, text })),
    yearly: vi.fn(async (year: string) => ({ year: Number(year), books_finished: 0, readings_finished: 0, spent: 0 })),
    ...overrides,
  }
}

export function failure(status: number): ApiError {
  return new ApiError(status, 'エラー')
}

export { flushPromises }

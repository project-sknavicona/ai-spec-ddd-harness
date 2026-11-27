// FEAT-0005 API の呼び方（画面が送る要求の形）
import { describe, it, expect } from 'vitest'
import { createHttpApi, ApiError } from '../src/api'

function recorder(status = 200, body: unknown = {}) {
  const calls: { url: string; method: string; body: string | undefined }[] = []
  const fetcher = (async (url: string, init?: RequestInit) => {
    calls.push({ url, method: init?.method ?? 'GET', body: init?.body as string | undefined })
    return new Response(status === 204 ? null : JSON.stringify(body), { status })
  }) as unknown as typeof fetch
  return { calls, api: createHttpApi(fetcher) }
}

describe('API の呼び方', () => {
  it('AC-0005-02 本の登録は POST /api/books に題名と著者を送る', async () => {
    const { calls, api } = recorder(201, { id: 1, title: 'T', author: 'A', isbn: null })
    await api.createBook('T', 'A')
    expect(calls).toEqual([{ url: '/api/books', method: 'POST', body: JSON.stringify({ title: 'T', author: 'A' }) }])
  })

  it('AC-0005-05 買った記録・読んだ記録・学んだこと・読み終えた日の送り先', async () => {
    const { calls, api } = recorder(201, {})
    await api.addPurchase(3, { date: '2026-01-01', place: 'p', price: 100 })
    await api.addReading(3, { started: '2026-01-01' })
    await api.addNote(7, 'メモ')
    await api.finishReading(7, '2026-02-01')
    expect(calls.map((c) => [c.method, c.url])).toEqual([
      ['POST', '/api/books/3/purchases'],
      ['POST', '/api/books/3/readings'],
      ['POST', '/api/readings/7/notes'],
      ['PATCH', '/api/readings/7'],
    ])
    expect(JSON.parse(calls[3].body as string)).toEqual({ finished: '2026-02-01' })
  })

  it('AC-0005-06 集計は GET /api/stats/yearly?year=2026 を呼ぶ', async () => {
    const { calls, api } = recorder(200, { year: 2026, books_finished: 0, readings_finished: 0, spent: 0 })
    await api.yearly('2026')
    expect(calls).toEqual([{ url: '/api/stats/yearly?year=2026', method: 'GET', body: undefined }])
  })

  it('AC-0005-07 削除は DELETE /api/books/{id} で、409 は ApiError になる', async () => {
    const { calls, api } = recorder(409, { error: 'x' })
    await expect(api.deleteBook(5)).rejects.toMatchObject({ status: 409 })
    expect(calls[0]).toMatchObject({ url: '/api/books/5', method: 'DELETE' })
    await expect(api.deleteBook(5)).rejects.toBeInstanceOf(ApiError)
  })

  it('AC-0005-08 削除が 204 なら成功する', async () => {
    const { api } = recorder(204)
    await expect(api.deleteBook(5)).resolves.toBeUndefined()
  })
})

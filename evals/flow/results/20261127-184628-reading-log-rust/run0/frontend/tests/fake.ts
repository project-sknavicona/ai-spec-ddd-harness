import type { Handler } from './helpers'

export interface FakeBook {
  id: number
  title: string
  author: string
  isbn: string | null
  purchases: any[]
  readings: any[]
}

/** 本が 1 冊の、状態を持つ偽の API。 */
export function fakeServer(book: Partial<FakeBook> = {}, over: Handler = () => undefined): Handler {
  const b: FakeBook = { id: 1, title: 'A', author: 'X', isbn: null, purchases: [], readings: [], ...book }
  let next = 100
  return (method, path, body) => {
    const o = over(method, path, body)
    if (o) return o
    if (method === 'GET' && path === '/api/books/1') return { status: 200, body: b }
    if (method === 'GET' && path === '/api/books') return { status: 200, body: [b] }
    if (method === 'POST' && path === '/api/books/1/purchases') {
      const p = { id: next++, book_id: 1, ...body }
      b.purchases.push(p)
      return { status: 201, body: p }
    }
    if (method === 'POST' && path === '/api/books/1/readings') {
      const r = { id: next++, book_id: 1, started: body.started, finished: body.finished ?? null, notes: [] as any[] }
      b.readings.push(r)
      return { status: 201, body: r }
    }
    const m = path.match(/^\/api\/readings\/(\d+)(\/notes)?$/)
    if (m) {
      const r = b.readings.find((x) => x.id === Number(m[1]))
      if (!r) return undefined
      if (method === 'PATCH') {
        r.finished = body.finished
        return { status: 200, body: r }
      }
      if (method === 'POST' && m[2]) {
        const n = { id: next++, reading_id: r.id, text: body.text }
        r.notes.push(n)
        return { status: 201, body: n }
      }
    }
    if (method === 'DELETE' && path === '/api/books/1') return { status: 204 }
    return undefined
  }
}

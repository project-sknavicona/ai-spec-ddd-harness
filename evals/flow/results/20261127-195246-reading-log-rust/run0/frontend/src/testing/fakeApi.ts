// テスト用：バックエンドの約束（JSON の API）を、メモリの上で再現する。
import { vi } from 'vitest'

interface FakeBook {
  id: number
  title: string
  author: string
  isbn: string | null
}

interface FakePurchase {
  id: number
  book_id: number
  date: string
  place: string | null
  price: number
}

interface FakeReading {
  id: number
  book_id: number
  started: string
  finished: string | null
}

interface FakeNote {
  id: number
  reading_id: number
  text: string
}

export interface FakeServer {
  books: FakeBook[]
  purchases: FakePurchase[]
  readings: FakeReading[]
  notes: FakeNote[]
  booksWithRecords: Set<number>
  calls: { method: string; path: string }[]
  offline: boolean
}

function isRealDate(value: unknown): value is string {
  if (typeof value !== 'string' || !/^\d{4}-\d{2}-\d{2}$/.test(value)) return false
  const d = new Date(`${value}T00:00:00Z`)
  return !Number.isNaN(d.getTime()) && d.toISOString().slice(0, 10) === value
}

function reply(status: number, body: unknown): Response {
  const text = body === undefined ? '' : JSON.stringify(body)
  return new Response(status === 204 ? null : text, { status })
}

export function installFakeApi(): FakeServer {
  const server: FakeServer = {
    books: [],
    purchases: [],
    readings: [],
    notes: [],
    booksWithRecords: new Set(),
    calls: [],
    offline: false,
  }
  let nextId = 1
  let nextRecordId = 1
  vi.stubGlobal(
    'fetch',
    vi.fn(async (path: string, init?: RequestInit) => {
      const method = init?.method ?? 'GET'
      server.calls.push({ method, path })
      if (server.offline) throw new TypeError('Failed to fetch')
      if (method === 'POST' && path === '/api/books') {
        const body = JSON.parse(String(init?.body))
        if (!String(body.title ?? '').trim()) return reply(400, { error: '題名を入力してください' })
        if (!String(body.author ?? '').trim()) return reply(400, { error: '著者を入力してください' })
        if (body.isbn === '9784003101019') return reply(400, { error: 'ISBN のチェックディジットが合いません' })
        const book = { id: nextId++, title: body.title, author: body.author, isbn: body.isbn ?? null }
        server.books.push(book)
        return reply(201, book)
      }
      if (method === 'GET' && path === '/api/books') return reply(200, server.books)
      const m = path.match(/^\/api\/books\/(\d+)$/)
      if (m) {
        const id = Number(m[1])
        const book = server.books.find((b) => b.id === id)
        if (!book) return reply(404, { error: '本が見つかりません' })
        if (method === 'GET') {
          const byDate = <T extends { id: number }>(rows: T[], key: (r: T) => string) =>
            [...rows].sort((a, b) => key(a).localeCompare(key(b)) || a.id - b.id)
          return reply(200, {
            ...book,
            purchases: byDate(server.purchases.filter((p) => p.book_id === id), (p) => p.date),
            readings: byDate(server.readings.filter((r) => r.book_id === id), (r) => r.started).map((r) => ({
              ...r,
              notes: server.notes.filter((n) => n.reading_id === r.id),
            })),
          })
        }
        if (method === 'DELETE') {
          if (
            server.booksWithRecords.has(id) ||
            server.purchases.some((p) => p.book_id === id) ||
            server.readings.some((r) => r.book_id === id)
          ) {
            return reply(409, { error: '買った記録か読んだ記録がある本は消せません' })
          }
          server.books = server.books.filter((b) => b.id !== id)
          return reply(204, undefined)
        }
      }
      if (method === 'GET' && path.startsWith('/api/stats/yearly')) {
        const years = new URL(path, 'http://localhost').searchParams.getAll('year')
        if (years.length !== 1 || !/^\d{4}$/.test(years[0]) || Number(years[0]) < 1000) {
          return reply(400, { error: '年は、1000〜9999 の 4 桁の整数で、1 つだけ入力してください' })
        }
        const prefix = `${years[0]}-`
        const done = server.readings.filter((r) => r.finished?.startsWith(prefix))
        return reply(200, {
          year: Number(years[0]),
          books_finished: new Set(done.map((r) => r.book_id)).size,
          readings_finished: done.length,
          spent: server.purchases.filter((p) => p.date.startsWith(prefix)).reduce((sum, p) => sum + p.price, 0),
        })
      }
      const sub = path.match(/^\/api\/(books|readings|purchases)\/(\d+)(?:\/(purchases|readings|notes))?$/)
      if (sub) {
        const [, kind, idText, child] = sub
        const id = Number(idText)
        const body = init?.body ? JSON.parse(String(init.body)) : {}
        if (kind === 'books' && child === 'purchases' && method === 'POST') {
          if (!server.books.some((b) => b.id === id)) return reply(404, { error: '本が見つかりません' })
          if (!isRealDate(body.date)) return reply(400, { error: '買った日は、実在する日付で入力してください' })
          if (!Number.isInteger(body.price) || body.price < 0) {
            return reply(400, { error: '価格は、0 円以上の整数で入力してください' })
          }
          const place = typeof body.place === 'string' && body.place.trim() ? body.place.trim() : null
          const p = { id: nextRecordId++, book_id: id, date: body.date, place, price: body.price }
          server.purchases.push(p)
          return reply(201, p)
        }
        if (kind === 'books' && child === 'readings' && method === 'POST') {
          if (!server.books.some((b) => b.id === id)) return reply(404, { error: '本が見つかりません' })
          if (!isRealDate(body.started)) return reply(400, { error: '読み始めた日は、実在する日付で入力してください' })
          if (body.finished != null && (!isRealDate(body.finished) || body.finished < body.started)) {
            return reply(400, { error: '読み終えた日は、読み始めた日と同じか、それより後の日付にしてください' })
          }
          if (server.readings.some((r) => r.book_id === id && r.finished === null)) {
            return reply(409, { error: '読み終えていない読んだ記録があるので、新しい記録は加えられません' })
          }
          const r = { id: nextRecordId++, book_id: id, started: body.started, finished: body.finished ?? null }
          server.readings.push(r)
          return reply(201, r)
        }
        if (kind === 'readings' && !child && method === 'PATCH') {
          const r = server.readings.find((x) => x.id === id)
          if (!r) return reply(404, { error: '読んだ記録が見つかりません' })
          if (!isRealDate(body.finished) || body.finished < r.started) {
            return reply(400, { error: '読み終えた日は、読み始めた日と同じか、それより後の日付にしてください' })
          }
          if (r.finished) return reply(409, { error: 'この読んだ記録は、すでに読み終えています' })
          r.finished = body.finished
          return reply(200, r)
        }
        if (kind === 'readings' && child === 'notes' && method === 'POST') {
          if (!server.readings.some((x) => x.id === id)) return reply(404, { error: '読んだ記録が見つかりません' })
          if (typeof body.text !== 'string' || !body.text.trim()) {
            return reply(400, { error: '学んだことを入力してください' })
          }
          const n = { id: nextRecordId++, reading_id: id, text: body.text.trim() }
          server.notes.push(n)
          return reply(201, n)
        }
        if (kind === 'purchases' && !child && method === 'DELETE') {
          if (!server.purchases.some((p) => p.id === id)) return reply(404, { error: '買った記録が見つかりません' })
          server.purchases = server.purchases.filter((p) => p.id !== id)
          return reply(204, undefined)
        }
        if (kind === 'readings' && !child && method === 'DELETE') {
          if (!server.readings.some((r) => r.id === id)) return reply(404, { error: '読んだ記録が見つかりません' })
          server.readings = server.readings.filter((r) => r.id !== id)
          server.notes = server.notes.filter((n) => n.reading_id !== id)
          return reply(204, undefined)
        }
      }
      return reply(404, { error: '見つかりません' })
    }),
  )
  return server
}

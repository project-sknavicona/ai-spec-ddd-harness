// テスト用の、メモリ上の簡単なバックエンド。fetch の代わりに使う。
export interface FakeBook {
  id: number
  title: string
  author: string
  isbn: string | null
  purchases: unknown[]
  readings: unknown[]
}

export interface FakeStats {
  books_finished: number
  readings_finished: number
  spent: number
}

export function installFakeBackend(initial: FakeBook[] = [], stats: Record<number, FakeStats> = {}) {
  const books: FakeBook[] = [...initial]
  let nextReadingId = 100
  let nextNoteId = 1
  let nextId = books.reduce((m, b) => Math.max(m, b.id), 0) + 1
  const calls: string[] = []
  const reply = (status: number, body: unknown) =>
    new Response(status === 204 ? null : JSON.stringify(body), { status })
  const fake = async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = String(input)
    const method = init?.method ?? 'GET'
    calls.push(`${method} ${url}`)
    const pm = url.match(/^\/api\/books\/(\d+)\/purchases$/)
    if (pm && method === 'POST') {
      const target = books.find((b) => b.id === Number(pm[1]))
      if (!target) return reply(404, { error: '本が見つかりません' })
      const p = JSON.parse(String(init?.body ?? '{}'))
      if (!Number.isInteger(p.price) || p.price < 0) return reply(400, { error: '価格は 0 円以上の整数で入れてください（小数や文字は使えません）' })
      if (!p.date || !p.place) return reply(400, { error: '買った日と買った場所を入れてください' })
      const rec = { id: target.purchases.length + 1, book_id: target.id, ...p }
      target.purchases.push(rec)
      target.purchases.sort((a, b) => String((a as { date: string }).date).localeCompare(String((b as { date: string }).date)))
      return reply(201, rec)
    }
    const sm = url.match(/^\/api\/stats\/yearly(?:\?year=(.*))?$/)
    if (sm && method === 'GET') {
      if (!sm[1]) return reply(400, { error: '年を入れてください' })
      const year = Number(sm[1])
      if (!/^\d+$/.test(sm[1]) || year < 1 || year > 9999) {
        return reply(400, { error: '年は 1 から 9999 の整数で入れてください' })
      }
      return reply(200, { year, ...(stats[year] ?? { books_finished: 0, readings_finished: 0, spent: 0 }) })
    }
    const rm = url.match(/^\/api\/books\/(\d+)\/readings$/)
    if (rm && method === 'POST') {
      const target = books.find((b) => b.id === Number(rm[1]))
      if (!target) return reply(404, { error: '本が見つかりません' })
      const p = JSON.parse(String(init?.body ?? '{}'))
      if (!p.started) return reply(400, { error: '読み始めた日を入れてください' })
      if (p.finished && p.finished < p.started) {
        return reply(400, { error: '読み終えた日は、読み始めた日と同じ日かそれ以降にしてください' })
      }
      const rec = { id: nextReadingId++, book_id: target.id, started: p.started, finished: p.finished || null, notes: [] }
      target.readings.push(rec)
      target.readings.sort((a, b) => String((a as { started: string }).started).localeCompare(String((b as { started: string }).started)))
      return reply(201, rec)
    }
    const nm = url.match(/^\/api\/readings\/(\d+)\/notes$/)
    if (nm && method === 'POST') {
      type R = { id: number; notes: unknown[] }
      const target = books.flatMap((b) => b.readings as R[]).find((r) => r.id === Number(nm[1]))
      if (!target) return reply(404, { error: '読んだ記録が見つかりません' })
      const p = JSON.parse(String(init?.body ?? '{}'))
      if (!String(p.text ?? '').trim()) return reply(400, { error: '学んだことを入れてください' })
      const rec = { id: nextNoteId++, reading_id: target.id, text: String(p.text).trim() }
      target.notes.push(rec)
      return reply(201, rec)
    }
    const m = url.match(/^\/api\/books(?:\/(\d+))?$/)
    if (!m) return reply(404, { error: '指定された場所が見つかりません' })
    const body = init?.body ? JSON.parse(String(init.body)) : {}
    if (!m[1] && method === 'GET') return reply(200, books.map(({ purchases, readings, ...b }) => b))
    if (!m[1] && method === 'POST') {
      if (!String(body.title ?? '').trim()) return reply(400, { error: '題名を入れてください' })
      if (body.isbn === '9780306406158') return reply(400, { error: 'ISBN のチェックディジットが合いません' })
      const b: FakeBook = { id: nextId++, title: body.title, author: body.author, isbn: String(body.isbn ?? '').trim() || null, purchases: [], readings: [] }
      books.push(b)
      const { purchases, readings, ...out } = b
      return reply(201, out)
    }
    const book = books.find((b) => b.id === Number(m[1]))
    if (!book) return reply(404, { error: '本が見つかりません' })
    if (method === 'GET') return reply(200, book)
    if (method === 'DELETE') {
      if (book.purchases.length + book.readings.length > 0) return reply(409, { error: '買った記録か読んだ記録がある本は消せません' })
      books.splice(books.indexOf(book), 1)
      return reply(204, null)
    }
    return reply(405, { error: 'この操作は使えません' })
  }
  globalThis.fetch = fake as typeof fetch
  return { books, calls }
}

// FEAT-0002 本ごとの履歴（画面の部分）。API の部分は backend/tests/feat0002.rs。
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { mount, flushPromises, type VueWrapper } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import App from '../src/App.vue'
import { makeRouter } from '../src/router'

type Note = { id: number; reading_id: number; text: string }
type Reading = { id: number; book_id: number; started: string; finished: string | null; notes: Note[] }
type Purchase = { id: number; book_id: number; date: string; place: string; price: number }
type Detail = { id: number; title: string; author: string; isbn: string | null; purchases: Purchase[]; readings: Reading[] }

// 小さな偽のバックエンド：1 冊の本と、その記録だけを持つ。
function fakeBackend(book: Detail) {
  let nextId = 100
  const calls: { method: string; url: string; body: any }[] = []
  const fetchMock = vi.fn(async (url: string, init?: RequestInit) => {
    const method = init?.method ?? 'GET'
    const body = init?.body ? JSON.parse(String(init.body)) : undefined
    calls.push({ method, url, body })
    const json = (status: number, b: unknown) => new Response(JSON.stringify(b), { status })
    if (url === `/api/books/${book.id}` && method === 'GET') return json(200, book)
    if (url === `/api/books/${book.id}/purchases` && method === 'POST') {
      const p = { id: nextId++, book_id: book.id, ...body }
      book.purchases.push(p)
      return json(201, p)
    }
    if (url === `/api/books/${book.id}/readings` && method === 'POST') {
      const r = { id: nextId++, book_id: book.id, started: body.started, finished: body.finished ?? null, notes: [] }
      book.readings.push(r)
      return json(201, { ...r, notes: undefined })
    }
    let m = url.match(/^\/api\/readings\/(\d+)$/)
    if (m && method === 'PATCH') {
      const r = book.readings.find((x) => x.id === Number(m![1]))!
      Object.assign(r, body)
      return json(200, r)
    }
    m = url.match(/^\/api\/readings\/(\d+)\/notes$/)
    if (m && method === 'POST') {
      const r = book.readings.find((x) => x.id === Number(m![1]))!
      const n = { id: nextId++, reading_id: r.id, text: body.text }
      r.notes.push(n)
      return json(201, n)
    }
    return json(404, { error: '見つかりません' })
  })
  vi.stubGlobal('fetch', fetchMock)
  return { calls }
}

const emptyBook = (): Detail => ({ id: 1, title: '複利の書', author: '著者', isbn: null, purchases: [], readings: [] })

async function open(): Promise<VueWrapper> {
  const router = makeRouter(createMemoryHistory())
  router.push('/books/1')
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return wrapper
}

const t = (w: VueWrapper, id: string) => w.get(`[data-testid="${id}"]`)

beforeEach(() => {
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})
afterEach(() => vi.unstubAllGlobals())

describe('FEAT-0002 画面', () => {
  // AC-0002-02
  it('AC-0002-02 買った記録を入力して記録すると、日付と価格が出る', async () => {
    const { calls } = fakeBackend(emptyBook())
    const w = await open()
    await t(w, 'purchase-date').setValue('2026-03-01')
    await t(w, 'purchase-place').setValue('神保町の古書店')
    await t(w, 'purchase-price').setValue(1500)
    await t(w, 'purchase-submit').trigger('click')
    await flushPromises()
    const post = calls.find((c) => c.method === 'POST')!
    expect(post.body).toEqual({ date: '2026-03-01', place: '神保町の古書店', price: 1500 })
    const item = w.get('[data-testid="purchase-item"]').text()
    expect(item).toContain('2026-03-01')
    expect(item).toContain('1,500 円')
    expect(item).toContain('神保町の古書店')
  })

  // AC-0002-10
  it('AC-0002-10 読み始めた日だけで記録すると、読書中と分かる', async () => {
    const { calls } = fakeBackend(emptyBook())
    const w = await open()
    await t(w, 'reading-started').setValue('2026-04-01')
    await t(w, 'reading-submit').trigger('click')
    await flushPromises()
    expect(calls.find((c) => c.method === 'POST')!.body).toEqual({ started: '2026-04-01' })
    const items = w.findAll('[data-testid="reading-item"]')
    expect(items).toHaveLength(1)
    expect(items[0].text()).toContain('2026-04-01')
    expect(items[0].text()).toContain('読書中')
    expect((items[0].get('[data-testid="reading-finish-date"]').element as HTMLInputElement).value).toBe('')
  })

  // AC-0002-18
  it('AC-0002-18 読書中の記録に読み終えた日を入れられる', async () => {
    const book = emptyBook()
    book.readings.push({ id: 7, book_id: 1, started: '2026-04-01', finished: null, notes: [] })
    const { calls } = fakeBackend(book)
    const w = await open()
    const item = w.get('[data-testid="reading-item"]')
    expect(item.text()).toContain('読書中')
    await item.get('[data-testid="reading-finish-date"]').setValue('2026-04-20')
    await item.get('[data-testid="reading-finish-submit"]').trigger('click')
    await flushPromises()
    expect(calls.find((c) => c.method === 'PATCH')!.body).toEqual({ finished: '2026-04-20' })
    const after = w.get('[data-testid="reading-item"]').text()
    expect(after).toContain('2026-04-20')
    expect(after).not.toContain('読書中')
  })

  // AC-0002-26
  it('AC-0002-26 読んだ記録の中に、学んだことを足せる', async () => {
    const book = emptyBook()
    book.readings.push({ id: 7, book_id: 1, started: '2026-04-01', finished: null, notes: [] })
    fakeBackend(book)
    const w = await open()
    const item = w.get('[data-testid="reading-item"]')
    await item.get('[data-testid="note-text"]').setValue('複利は時間が味方')
    await item.get('[data-testid="note-submit"]').trigger('click')
    await flushPromises()
    const notes = w.get('[data-testid="reading-item"]').findAll('[data-testid="note-item"]')
    expect(notes).toHaveLength(1)
    expect(notes[0].text()).toContain('複利は時間が味方')
  })

  // AC-0002-31
  it('AC-0002-31 買った記録・読んだ記録・学んだことが、API と同じ並びで 1 つの画面に出る', async () => {
    const book = emptyBook()
    book.purchases.push(
      { id: 1, book_id: 1, date: '2026-01-01', place: '古い店', price: 100 },
      { id: 2, book_id: 1, date: '2026-05-01', place: '新しい店', price: 12000 },
    )
    book.readings.push(
      { id: 5, book_id: 1, started: '2026-01-01', finished: '2026-01-02', notes: [
        { id: 1, reading_id: 5, text: '一つ目' }, { id: 2, reading_id: 5, text: '二つ目' } ] },
      { id: 6, book_id: 1, started: '2026-05-01', finished: null, notes: [] },
    )
    fakeBackend(book)
    const w = await open()
    const purchases = w.findAll('[data-testid="purchase-item"]').map((x) => x.text())
    expect(purchases).toHaveLength(2)
    expect(purchases[0]).toContain('古い店')
    expect(purchases[1]).toContain('12,000 円')
    const readings = w.findAll('[data-testid="reading-item"]')
    expect(readings).toHaveLength(2)
    expect(readings[0].text()).toContain('2026-01-01')
    expect(readings[1].text()).toContain('2026-05-01')
    expect(readings[1].text()).toContain('読書中')
    expect(readings[0].findAll('[data-testid="note-item"]').map((n) => n.text())).toEqual(['一つ目', '二つ目'])
  })

  // AC-0002-32
  it('AC-0002-32 記録の無い本は、題名と、記録が無いことの知らせが出る', async () => {
    fakeBackend(emptyBook())
    const w = await open()
    expect(t(w, 'book-detail-title').text()).toBe('複利の書')
    expect(w.get('.empty').text()).toContain('まだ記録がありません')
    expect(w.findAll('[data-testid="purchase-item"]')).toHaveLength(0)
    expect(w.findAll('[data-testid="reading-item"]')).toHaveLength(0)
  })

  // AC-0002-33
  it('AC-0002-33 ISBN が無い本は「ISBN なし」と出る', async () => {
    fakeBackend(emptyBook())
    const w = await open()
    expect(t(w, 'book-detail-isbn').text()).toBe('ISBN なし')
  })
})

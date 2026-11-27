import { afterEach, describe, expect, it, vi } from 'vitest'
import { click, mockApi, mountApp, tid, tids, type } from './helpers'
import { fakeServer } from './fake'

afterEach(() => {
  document.body.innerHTML = ''
  vi.restoreAllMocks()
})

const val = (w: any, id: string) => (tid(w, id).element as HTMLInputElement).value

describe('AC-0005-06 本の画面の並び', () => {
  it('買った記録と読んだ記録を日付の古い順に出し、学んだことを含める', async () => {
    mockApi(
      fakeServer({
        purchases: [
          { id: 1, book_id: 1, date: '2026-03-01', place: 'x', price: 100 },
          { id: 2, book_id: 1, date: '2026-01-15', place: 'y', price: 2400 },
        ],
        readings: [
          { id: 3, book_id: 1, started: '2026-05-01', finished: null, notes: [] },
          { id: 4, book_id: 1, started: '2026-02-01', finished: '2026-02-05', notes: [{ id: 9, reading_id: 4, text: '学び' }] },
        ],
      }),
    )
    const { wrapper } = await mountApp('/books/1')
    expect(tid(wrapper, 'book-detail-title').text()).toBe('A')
    const p = tids(wrapper, 'purchase-item').map((x) => x.text())
    expect(p[0]).toContain('2026-01-15')
    expect(p[0]).toContain('2400')
    expect(p[1]).toContain('2026-03-01')
    const r = tids(wrapper, 'reading-item')
    expect(r[0].text()).toContain('2026-02-01')
    expect(r[1].text()).toContain('2026-05-01')
    expect(r[0].findAll('[data-testid="note-item"]')).toHaveLength(1)
  })
})

describe('AC-0005-07 ISBN', () => {
  it('book-detail-isbn に ISBN が出る', async () => {
    mockApi(fakeServer({ isbn: '9784774184111' }))
    const { wrapper } = await mountApp('/books/1')
    expect(tid(wrapper, 'book-detail-isbn').text()).toContain('9784774184111')
  })
})

describe('AC-0005-08 買った記録', () => {
  it('足して、価格を含め、入力欄を空にする', async () => {
    const calls = mockApi(fakeServer())
    const { wrapper } = await mountApp('/books/1')
    await type(wrapper, 'purchase-date', '2026-01-15')
    await type(wrapper, 'purchase-place', '駅前書店')
    await type(wrapper, 'purchase-price', 2400)
    await click(wrapper, 'purchase-submit')
    expect(calls.find((c) => c.method === 'POST')!.body).toEqual({ date: '2026-01-15', place: '駅前書店', price: 2400 })
    const items = tids(wrapper, 'purchase-item')
    expect(items).toHaveLength(1)
    expect(items[0].text()).toContain('2400')
    for (const id of ['purchase-date', 'purchase-place', 'purchase-price']) expect(val(wrapper, id)).toBe('')
  })
})

describe('AC-0005-09 買った記録を API が断る', () => {
  it('error-message が出て、purchase-item は増えない', async () => {
    mockApi(fakeServer({}, (m, p) => (m === 'POST' && p.endsWith('/purchases') ? { status: 400, body: { error: '価格は 0 以上の整数で入れてください' } } : undefined)))
    const { wrapper } = await mountApp('/books/1')
    await click(wrapper, 'purchase-submit')
    expect(tid(wrapper, 'error-message').text()).toContain('価格')
    expect(tids(wrapper, 'purchase-item')).toHaveLength(0)
  })
})

describe('AC-0005-10 読んだ記録', () => {
  it('読み始めた日だけで記録し、読み終えた日の入力が出る', async () => {
    mockApi(fakeServer())
    const { wrapper } = await mountApp('/books/1')
    await type(wrapper, 'reading-started', '2026-02-01')
    await click(wrapper, 'reading-submit')
    expect(tids(wrapper, 'reading-item')).toHaveLength(1)
    expect(val(wrapper, 'reading-started')).toBe('')
    expect(val(wrapper, 'reading-finished')).toBe('')
    const item = tids(wrapper, 'reading-item')[0]
    expect(item.find('[data-testid="reading-finish-date"]').exists()).toBe(true)
    expect(item.find('[data-testid="reading-finish-submit"]').exists()).toBe(true)
  })
})

describe('AC-0005-11 読み終えた日を後から入れる', () => {
  it('PATCH が送られ、読み終えた日が出て、入力は消える', async () => {
    const calls = mockApi(fakeServer({ readings: [{ id: 5, book_id: 1, started: '2026-02-01', finished: null, notes: [] }] }))
    const { wrapper } = await mountApp('/books/1')
    await type(wrapper, 'reading-finish-date', '2026-02-20')
    await click(wrapper, 'reading-finish-submit')
    const patch = calls.find((c) => c.method === 'PATCH')!
    expect(patch.path).toBe('/api/readings/5')
    expect(patch.body).toEqual({ finished: '2026-02-20' })
    const item = tids(wrapper, 'reading-item')[0]
    expect(item.text()).toContain('2026-02-20')
    expect(item.find('[data-testid="reading-finish-date"]').exists()).toBe(false)
  })
})

describe('AC-0005-12 読んだ記録を API が断る', () => {
  it('error-message が出て、reading-item は増えない', async () => {
    mockApi(
      fakeServer(
        { readings: [{ id: 5, book_id: 1, started: '2026-02-01', finished: null, notes: [] }] },
        (m, p) => (m === 'POST' && p.endsWith('/readings') ? { status: 409, body: { error: '読み終えていない記録がすでにあります' } } : undefined),
      ),
    )
    const { wrapper } = await mountApp('/books/1')
    await type(wrapper, 'reading-started', '2026-03-01')
    await click(wrapper, 'reading-submit')
    expect(tid(wrapper, 'error-message').text()).toContain('すでにあります')
    expect(tids(wrapper, 'reading-item')).toHaveLength(1)
  })
})

describe('AC-0005-13 学んだこと', () => {
  it('note-item が増え、note-text は空になる', async () => {
    mockApi(fakeServer({ readings: [{ id: 5, book_id: 1, started: '2026-02-01', finished: null, notes: [] }] }))
    const { wrapper } = await mountApp('/books/1')
    await type(wrapper, 'note-text', 'テストを先に書く')
    await click(wrapper, 'note-submit')
    const item = tids(wrapper, 'reading-item')[0]
    expect(item.findAll('[data-testid="note-item"]')).toHaveLength(1)
    expect((item.find('[data-testid="note-text"]').element as HTMLInputElement).value).toBe('')
  })
})

describe('AC-0005-20 読み終えた日を API が断る', () => {
  it('error-message が出て、読み終えていないまま', async () => {
    mockApi(
      fakeServer(
        { readings: [{ id: 5, book_id: 1, started: '2026-02-10', finished: null, notes: [] }] },
        (m) => (m === 'PATCH' ? { status: 400, body: { error: '読み終えた日は読み始めた日より前にできません' } } : undefined),
      ),
    )
    const { wrapper } = await mountApp('/books/1')
    await type(wrapper, 'reading-finish-date', '2026-02-01')
    await click(wrapper, 'reading-finish-submit')
    expect(tid(wrapper, 'error-message').exists()).toBe(true)
    expect(tids(wrapper, 'reading-item')[0].find('[data-testid="reading-finish-date"]').exists()).toBe(true)
  })
})

describe('AC-0005-20 読み終えた日を API が 409 で断る', () => {
  it('error-message が出て、読み終えていないまま', async () => {
    mockApi(
      fakeServer(
        { readings: [{ id: 5, book_id: 1, started: '2026-02-10', finished: null, notes: [] }] },
        (m) => (m === 'PATCH' ? { status: 409, body: { error: '読み終えた日は書き換えられません' } } : undefined),
      ),
    )
    const { wrapper } = await mountApp('/books/1')
    await type(wrapper, 'reading-finish-date', '2026-02-20')
    await click(wrapper, 'reading-finish-submit')
    expect(tid(wrapper, 'error-message').text()).toContain('書き換えられません')
    expect(tids(wrapper, 'reading-item')[0].find('[data-testid="reading-finish-date"]').exists()).toBe(true)
  })
})

describe('AC-0005-06 同じ日付の並び', () => {
  it('同じ日付の記録は、返された順（記録した順）のまま出す', async () => {
    mockApi(
      fakeServer({
        purchases: [
          { id: 1, book_id: 1, date: '2026-01-01', place: '先', price: 1 },
          { id: 2, book_id: 1, date: '2026-01-01', place: '後', price: 2 },
        ],
        readings: [
          { id: 3, book_id: 1, started: '2026-02-01', finished: null, notes: [] },
          { id: 4, book_id: 1, started: '2026-02-01', finished: '2026-02-03', notes: [] },
        ],
      }),
    )
    const { wrapper } = await mountApp('/books/1')
    const p = tids(wrapper, 'purchase-item').map((x) => x.text())
    expect(p[0]).toContain('先')
    expect(p[1]).toContain('後')
    const r = tids(wrapper, 'reading-item').map((x) => x.text())
    expect(r[0]).toContain('まだ')
    expect(r[1]).toContain('2026-02-03')
  })
})

describe('AC-0005-07 ISBN が無い本', () => {
  it('book-detail-isbn は空', async () => {
    mockApi(fakeServer({ isbn: null }))
    const { wrapper } = await mountApp('/books/1')
    expect(tid(wrapper, 'book-detail-isbn').exists()).toBe(true)
    expect(tid(wrapper, 'book-detail-isbn').text()).toBe('')
  })
})

describe('AC-0005-21 学んだことが空', () => {
  it('API に送らず error-message を出し、note-item は増えない', async () => {
    const calls = mockApi(fakeServer({ readings: [{ id: 5, book_id: 1, started: '2026-02-01', finished: null, notes: [] }] }))
    const { wrapper } = await mountApp('/books/1')
    await type(wrapper, 'note-text', '   ')
    await click(wrapper, 'note-submit')
    expect(calls.filter((c) => c.path.endsWith('/notes'))).toHaveLength(0)
    expect(tid(wrapper, 'error-message').exists()).toBe(true)
    expect(tids(wrapper, 'note-item')).toHaveLength(0)
  })
})

describe('AC-0005-14 削除を取り消す', () => {
  it('DELETE は送られず、本の画面のまま', async () => {
    const calls = mockApi(fakeServer())
    vi.spyOn(window, 'confirm').mockReturnValue(false)
    const { wrapper, router } = await mountApp('/books/1')
    await click(wrapper, 'book-delete')
    expect(calls.filter((c) => c.method === 'DELETE')).toHaveLength(0)
    expect(router.currentRoute.value.path).toBe('/books/1')
  })
})

describe('AC-0005-15 削除する', () => {
  it('DELETE が送られ、一覧へ戻る', async () => {
    const calls = mockApi(fakeServer())
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    const { wrapper, router } = await mountApp('/books/1')
    await click(wrapper, 'book-delete')
    expect(calls.filter((c) => c.method === 'DELETE')).toHaveLength(1)
    expect(router.currentRoute.value.path).toBe('/')
  })
})

describe('AC-0005-16 記録のある本の削除', () => {
  it('本の画面のまま error-message が出る', async () => {
    mockApi(fakeServer({}, (m) => (m === 'DELETE' ? { status: 409, body: { error: '記録がある本は消せません' } } : undefined)))
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    const { wrapper, router } = await mountApp('/books/1')
    await click(wrapper, 'book-delete')
    expect(router.currentRoute.value.path).toBe('/books/1')
    expect(tid(wrapper, 'error-message').text()).toContain('消せません')
  })
})

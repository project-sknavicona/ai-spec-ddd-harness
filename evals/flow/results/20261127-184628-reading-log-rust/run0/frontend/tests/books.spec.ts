import { afterEach, describe, expect, it } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { click, mockApi, mountApp, tid, tids, type } from './helpers'

afterEach(() => {
  document.body.innerHTML = ''
})

const book = (id: number, title: string) => ({ id, title, author: 'X', isbn: null })

describe('AC-0005-01 本の一覧', () => {
  it('登録した順に並び、empty-state は出ず、ナビがある', async () => {
    mockApi((m, p) => (p === '/api/books' ? { status: 200, body: [book(1, 'A'), book(2, 'B')] } : undefined))
    const { wrapper } = await mountApp('/')
    const items = tids(wrapper, 'book-item')
    expect(items.map((i) => i.text())).toEqual([expect.stringContaining('A'), expect.stringContaining('B')])
    expect(tid(wrapper, 'empty-state').exists()).toBe(false)
    expect(tid(wrapper, 'nav-books').exists()).toBe(true)
    expect(tid(wrapper, 'nav-stats').exists()).toBe(true)
  })
})

describe('AC-0005-02 本が無いとき', () => {
  it('empty-state が出る', async () => {
    mockApi((m, p) => (p === '/api/books' ? { status: 200, body: [] } : undefined))
    const { wrapper } = await mountApp('/')
    expect(tid(wrapper, 'empty-state').exists()).toBe(true)
    expect(tids(wrapper, 'book-item')).toHaveLength(0)
    expect(tid(wrapper, 'error-message').exists()).toBe(false)
  })
})

describe('AC-0005-03 本の登録', () => {
  it('送って、一覧に足し、入力欄を空にする', async () => {
    const calls = mockApi((m, p, b) => {
      if (p === '/api/books' && m === 'GET') return { status: 200, body: [] }
      if (p === '/api/books' && m === 'POST') return { status: 201, body: { id: 1, ...b, isbn: null } }
    })
    const { wrapper } = await mountApp('/')
    await type(wrapper, 'book-title', 'A')
    await type(wrapper, 'book-author', 'B')
    await click(wrapper, 'book-submit')
    const post = calls.find((c) => c.method === 'POST')!
    expect(post.body).toEqual({ title: 'A', author: 'B' })
    expect(tids(wrapper, 'book-item')).toHaveLength(1)
    for (const id of ['book-title', 'book-author', 'book-isbn']) {
      expect((tid(wrapper, id).element as HTMLInputElement).value).toBe('')
    }
  })
})

describe('AC-0005-04 題名が空', () => {
  it('API に送らず error-message を出す', async () => {
    const calls = mockApi((m, p) => (p === '/api/books' ? { status: 200, body: [] } : undefined))
    const { wrapper } = await mountApp('/')
    await type(wrapper, 'book-author', 'B')
    await click(wrapper, 'book-submit')
    expect(calls.filter((c) => c.method === 'POST')).toHaveLength(0)
    expect(tid(wrapper, 'error-message').exists()).toBe(true)
  })
})

describe('AC-0005-05 API が登録を断る', () => {
  it('error-message が出て、book-item は増えない', async () => {
    mockApi((m, p) => {
      if (m === 'GET' && p === '/api/books') return { status: 200, body: [] }
      if (m === 'POST') return { status: 409, body: { error: '同じ ISBN の本がすでにあります' } }
    })
    const { wrapper } = await mountApp('/')
    await type(wrapper, 'book-title', 'A')
    await type(wrapper, 'book-author', 'B')
    await click(wrapper, 'book-submit')
    expect(tid(wrapper, 'error-message').text()).toContain('同じ ISBN')
    expect(tids(wrapper, 'book-item')).toHaveLength(0)
  })
})

describe('AC-0005-03 ISBN を入れた登録', () => {
  it('ISBN を、入れたまま送る', async () => {
    const calls = mockApi((m, p, b) => {
      if (m === 'GET' && p === '/api/books') return { status: 200, body: [] }
      if (m === 'POST') return { status: 201, body: { id: 8, ...b } }
    })
    const { wrapper } = await mountApp('/')
    await type(wrapper, 'book-title', 'T')
    await type(wrapper, 'book-author', 'U')
    await type(wrapper, 'book-isbn', '4-7741-8411-X')
    await click(wrapper, 'book-submit')
    expect(calls.find((c) => c.method === 'POST')!.body.isbn).toBe('4-7741-8411-X')
  })
})

describe('AC-0005-06 book-item を押す', () => {
  it('その本の画面へ移る', async () => {
    mockApi((m, p) => {
      if (m === 'GET' && p === '/api/books') return { status: 200, body: [book(7, 'A')] }
      if (m === 'GET' && p === '/api/books/7') return { status: 200, body: { ...book(7, 'A'), purchases: [], readings: [] } }
    })
    const { wrapper, router } = await mountApp('/')
    await tids(wrapper, 'book-item')[0].trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/books/7')
    expect(tid(wrapper, 'book-detail-title').text()).toBe('A')
  })
})

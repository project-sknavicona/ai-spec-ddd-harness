// FEAT-0001 本の登録・一覧・削除（画面の部分）。API の部分は backend/tests/feat0001.rs。
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import App from '../src/App.vue'
import { makeRouter } from '../src/router'

type Book = { id: number; title: string; author: string; isbn: string | null }

// 小さな偽のバックエンド：本の登録・一覧・取得・削除だけを持つ。
function fakeBackend(initial: Book[], opts: { withRecords?: number[] } = {}) {
  const books = [...initial]
  const fetchMock = vi.fn(async (url: string, init?: RequestInit) => {
    const method = init?.method ?? 'GET'
    const json = (status: number, body: unknown) =>
      new Response(status === 204 ? null : JSON.stringify(body), { status })
    if (url === '/api/books' && method === 'GET') return json(200, books)
    if (url === '/api/books' && method === 'POST') {
      const sent = JSON.parse(String(init?.body))
      const created = { id: books.length + 1, title: sent.title, author: sent.author, isbn: null }
      books.push(created)
      return json(201, created)
    }
    const m = url.match(/^\/api\/books\/(\d+)$/)
    if (m) {
      const id = Number(m[1])
      const book = books.find((b) => b.id === id)
      if (!book) return json(404, { error: '本が見つかりません' })
      if (method === 'GET') return json(200, { ...book, purchases: [], readings: [] })
      if (method === 'DELETE') {
        if (opts.withRecords?.includes(id))
          return json(409, { error: '買った記録か読んだ記録がある本は消せません' })
        books.splice(books.indexOf(book), 1)
        return json(204, null)
      }
    }
    return json(404, { error: '見つかりません' })
  })
  vi.stubGlobal('fetch', fetchMock)
  return { books, fetchMock }
}

async function open(path: string) {
  const router = makeRouter(createMemoryHistory())
  router.push(path)
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return { wrapper, router }
}

const book1: Book = { id: 1, title: '吾輩は猫である', author: '夏目漱石', isbn: null }

beforeEach(() => {
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})
afterEach(() => vi.unstubAllGlobals())

describe('FEAT-0001 画面', () => {
  // AC-0001-16
  it('AC-0001-16 消すを押すと確認が出て、取り消すと本は残る', async () => {
    const { books } = fakeBackend([book1])
    const confirm = vi.fn((_message: string) => false)
    vi.stubGlobal('confirm', confirm)
    const { wrapper } = await open('/books/1')
    await wrapper.get('[data-testid="book-delete"]').trigger('click')
    await flushPromises()
    expect(confirm).toHaveBeenCalledTimes(1)
    expect(confirm.mock.calls[0][0]).toContain('吾輩は猫である')
    expect(confirm.mock.calls[0][0]).toContain('消して')
    expect(books).toHaveLength(1)
    expect(wrapper.find('[data-testid="book-detail-title"]').exists()).toBe(true)
  })

  // AC-0001-17
  it('AC-0001-17 確認を了承すると本が消え、一覧に戻る', async () => {
    const { books } = fakeBackend([book1])
    vi.stubGlobal('confirm', vi.fn(() => true))
    const { wrapper, router } = await open('/books/1')
    await wrapper.get('[data-testid="book-delete"]').trigger('click')
    await flushPromises()
    expect(books).toHaveLength(0)
    expect(router.currentRoute.value.path).toBe('/')
    expect(wrapper.findAll('[data-testid="book-item"]')).toHaveLength(0)
  })

  // AC-0001-18
  it('AC-0001-18 記録のある本は消せず、日本語の知らせが出る', async () => {
    const { books } = fakeBackend([book1], { withRecords: [1] })
    vi.stubGlobal('confirm', vi.fn(() => true))
    const { wrapper } = await open('/books/1')
    await wrapper.get('[data-testid="book-delete"]').trigger('click')
    await flushPromises()
    expect(books).toHaveLength(1)
    expect(wrapper.get('[data-testid="error-message"]').text()).toBe(
      '買った記録か読んだ記録がある本は消せません',
    )
  })

  // AC-0001-19
  it('AC-0001-19 本が 1 冊も無いとき、案内と登録の入力が出る', async () => {
    fakeBackend([])
    const { wrapper } = await open('/')
    const empty = wrapper.get('[data-testid="empty-state"]')
    expect(empty.text()).toContain('登録')
    for (const id of ['book-title', 'book-author', 'book-isbn', 'book-submit'])
      expect(wrapper.find(`[data-testid="${id}"]`).exists()).toBe(true)
    // 入力が使える：書いて登録すると、本が一覧に出て、案内は消える
    await wrapper.get('[data-testid="book-title"]').setValue('坊っちゃん')
    await wrapper.get('[data-testid="book-author"]').setValue('夏目漱石')
    await wrapper.get('[data-testid="book-submit"]').trigger('click')
    await flushPromises()
    expect(wrapper.findAll('[data-testid="book-item"]')).toHaveLength(1)
    expect(wrapper.find('[data-testid="empty-state"]').exists()).toBe(false)
  })

  // AC-0001-20
  it('AC-0001-20 本があるとき、案内は出ず、book-item が出る', async () => {
    fakeBackend([book1])
    const { wrapper } = await open('/')
    expect(wrapper.find('[data-testid="empty-state"]').exists()).toBe(false)
    expect(wrapper.findAll('[data-testid="book-item"]')).toHaveLength(1)
  })
})

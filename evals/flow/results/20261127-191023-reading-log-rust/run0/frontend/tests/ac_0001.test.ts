// FEAT-0001 本の登録・一覧・詳細・削除（画面の受入基準）
import { afterEach, describe, expect, it, vi } from 'vitest'
import { fakeApi, flushPromises, open, tid, type Call } from './helpers'

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})

/** 本を覚えている簡単な API */
function bookServer(initial: any[] = []) {
  const books = [...initial]
  const calls = fakeApi((c: Call) => {
    if (c.method === 'GET' && c.path === '/api/books') return { status: 200, body: books }
    if (c.method === 'POST' && c.path === '/api/books') {
      const b = { id: books.length + 1, title: c.body.title, author: c.body.author, isbn: c.body.isbn || null }
      books.push(b)
      return { status: 201, body: b }
    }
    const m = c.path.match(/^\/api\/books\/(\d+)$/)
    if (m && c.method === 'GET') {
      const b = books.find((x) => x.id === Number(m[1]))
      return b ? { status: 200, body: { ...b, purchases: [], readings: [] } } : undefined
    }
    if (m && c.method === 'DELETE') {
      const i = books.findIndex((x) => x.id === Number(m[1]))
      if (i >= 0) books.splice(i, 1)
      return { status: 204 }
    }
  })
  return { books, calls }
}

describe('AC-0001-17 本が無いときの案内', () => {
  it('empty-state が出て book-item は 0 件', async () => {
    bookServer()
    const { wrapper } = await open('/')
    expect(wrapper.find(tid('empty-state')).text()).toBe(
      'まだ本が登録されていません。題名と著者を入力して、最初の本を登録しましょう。',
    )
    expect(wrapper.findAll(tid('book-item'))).toHaveLength(0)
  })
})

describe('AC-0001-18 本を登録する', () => {
  it('book-item が増え、empty-state は消え、入力欄は空に戻る', async () => {
    const { calls } = bookServer()
    const { wrapper } = await open('/')
    await wrapper.find(tid('book-title')).setValue('吾輩は猫である')
    await wrapper.find(tid('book-author')).setValue('夏目漱石')
    await wrapper.find(tid('book-submit')).trigger('click')
    await flushPromises()
    const posts = calls.filter((c) => c.method === 'POST' && c.path === '/api/books')
    expect(posts).toHaveLength(1)
    expect(posts[0].body).toEqual({ title: '吾輩は猫である', author: '夏目漱石' })
    const items = wrapper.findAll(tid('book-item'))
    expect(items).toHaveLength(1)
    expect(items[0].text()).toContain('吾輩は猫である')
    expect(items[0].text()).toContain('夏目漱石')
    expect(wrapper.find(tid('empty-state')).exists()).toBe(false)
    expect((wrapper.find(tid('book-title')).element as HTMLInputElement).value).toBe('')
    expect((wrapper.find(tid('book-author')).element as HTMLInputElement).value).toBe('')
  })
})

describe('AC-0001-19 登録の誤りは、API の日本語の理由をそのまま出す', () => {
  it('ISBN の検査用の数字の誤り', async () => {
    const calls = fakeApi((c) => {
      if (c.method === 'GET') return { status: 200, body: [] }
      return { status: 400, body: { error: 'ISBN の検査用の数字が合いません' } }
    })
    const { wrapper } = await open('/')
    await wrapper.find(tid('book-title')).setValue('題')
    await wrapper.find(tid('book-author')).setValue('著')
    await wrapper.find(tid('book-isbn')).setValue('9780306406158')
    await wrapper.find(tid('book-submit')).trigger('click')
    await flushPromises()
    expect(calls.find((c) => c.method === 'POST')!.body.isbn).toBe('9780306406158')
    expect(wrapper.find(tid('error-message')).text()).toBe('ISBN の検査用の数字が合いません')
    expect(wrapper.findAll(tid('book-item'))).toHaveLength(0)
  })
  it('題名・著者が空でも、API の理由を出す', async () => {
    fakeApi((c) =>
      c.method === 'GET' ? { status: 200, body: [] } : { status: 400, body: { error: '題名を入力してください' } },
    )
    const { wrapper } = await open('/')
    await wrapper.find(tid('book-submit')).trigger('click')
    await flushPromises()
    expect(wrapper.find(tid('error-message')).text()).toBe('題名を入力してください')
  })
})

describe('AC-0001-20 本の画面へ移る', () => {
  it('book-item を押すと /books/{id} で題名と ISBN が出る', async () => {
    bookServer([
      { id: 1, title: '吾輩は猫である', author: '夏目漱石', isbn: null },
      { id: 2, title: '本二', author: '著二', isbn: '9780306406157' },
    ])
    const { wrapper, router } = await open('/')
    await wrapper.findAll(tid('book-item'))[0].trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/books/1')
    expect(wrapper.find(tid('book-detail-title')).text()).toContain('吾輩は猫である')
    expect(wrapper.find(tid('book-detail-isbn')).text()).toContain('ISBN なし')
  })
  it('ISBN がある本は、その ISBN が出る', async () => {
    bookServer([{ id: 2, title: '本二', author: '著二', isbn: '9780306406157' }])
    const { wrapper } = await open('/books/2')
    expect(wrapper.find(tid('book-detail-isbn')).text()).toContain('9780306406157')
  })
})

describe('AC-0001-21 本を消す前の確認', () => {
  it('confirm が false なら DELETE を呼ばず、本の画面のまま', async () => {
    const { calls } = bookServer([{ id: 1, title: '題', author: '著', isbn: null }])
    vi.spyOn(window, 'confirm').mockReturnValue(false)
    const { wrapper, router } = await open('/books/1')
    await wrapper.find(tid('book-delete')).trigger('click')
    await flushPromises()
    expect(calls.some((c) => c.method === 'DELETE')).toBe(false)
    expect(router.currentRoute.value.path).toBe('/books/1')
  })
  it('confirm が true なら DELETE を呼んで一覧へ移り、本は一覧に無い', async () => {
    const { calls } = bookServer([{ id: 1, title: '題', author: '著', isbn: null }])
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    const { wrapper, router } = await open('/books/1')
    await wrapper.find(tid('book-delete')).trigger('click')
    await flushPromises()
    expect(calls.some((c) => c.method === 'DELETE' && c.path === '/api/books/1')).toBe(true)
    expect(router.currentRoute.value.path).toBe('/')
    expect(wrapper.findAll(tid('book-item'))).toHaveLength(0)
  })
})

describe('AC-0001-22 記録のある本は消せない', () => {
  it('409 の理由を error-message に出し、本の画面のまま', async () => {
    const calls = fakeApi((c) => {
      if (c.method === 'DELETE') return { status: 409, body: { error: '記録のある本は消せません' } }
      if (c.path === '/api/books/1')
        return { status: 200, body: { id: 1, title: '題', author: '著', isbn: null, purchases: [{ id: 1, book_id: 1, date: '2026-03-05', place: null, price: 100 }], readings: [] } }
    })
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    const { wrapper, router } = await open('/books/1')
    await wrapper.find(tid('book-delete')).trigger('click')
    await flushPromises()
    expect(calls.filter((c) => c.method === 'DELETE' && c.path === '/api/books/1')).toHaveLength(1)
    expect(wrapper.find(tid('error-message')).text()).toBe('記録のある本は消せません')
    expect(router.currentRoute.value.path).toBe('/books/1')
    expect(wrapper.find(tid('book-detail-title')).exists()).toBe(true)
    expect(wrapper.find(tid('book-detail-title')).text()).toContain('題')
  })
})

describe('AC-0001-17 一覧を読み込めなかったとき', () => {
  it('error-message を出し、empty-state は出さない', async () => {
    fakeApi(() => ({ status: 500, body: { error: '内部の誤りが起きました' } }))
    const { wrapper } = await open('/')
    expect(wrapper.find(tid('error-message')).text()).toBe('内部の誤りが起きました')
    expect(wrapper.find(tid('empty-state')).exists()).toBe(false)
  })
})

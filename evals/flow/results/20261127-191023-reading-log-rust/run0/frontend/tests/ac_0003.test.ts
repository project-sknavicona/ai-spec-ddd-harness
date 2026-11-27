// FEAT-0003 読んだ記録と学んだこと（画面の受入基準）
import { afterEach, describe, expect, it, vi } from 'vitest'
import { fakeApi, flushPromises, open, tid, type Call } from './helpers'

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})

const BOOK = { id: 1, title: '吾輩は猫である', author: '夏目漱石', isbn: null }

/** 読んだ記録と学んだことを覚える API */
function readingServer(initial: any[] = [], failWith?: { status: number; error: string }) {
  const readings = initial.map((r) => ({ notes: [], ...r }))
  const calls = fakeApi((c: Call) => {
    if (c.method === 'GET' && c.path === '/api/books/1')
      return { status: 200, body: { ...BOOK, purchases: [], readings } }
    if (failWith && c.method !== 'GET') return { status: failWith.status, body: { error: failWith.error } }
    if (c.method === 'POST' && c.path === '/api/books/1/readings') {
      const r = { id: readings.length + 1, book_id: 1, started: c.body.started, finished: c.body.finished ?? null, notes: [] }
      readings.push(r)
      readings.sort((a, b) => (a.started < b.started ? -1 : a.started > b.started ? 1 : a.id - b.id))
      return { status: 201, body: r }
    }
    const fin = c.path.match(/^\/api\/readings\/(\d+)$/)
    if (fin && c.method === 'PATCH') {
      const r = readings.find((x) => x.id === Number(fin[1]))!
      r.finished = c.body.finished
      return { status: 200, body: r }
    }
    const note = c.path.match(/^\/api\/readings\/(\d+)\/notes$/)
    if (note && c.method === 'POST') {
      const r = readings.find((x) => x.id === Number(note[1]))!
      const n = { id: r.notes.length + 1, reading_id: r.id, text: c.body.text }
      r.notes.push(n)
      return { status: 201, body: n }
    }
  })
  return { readings, calls }
}

describe('AC-0003-15 読んだ記録が無いとき', () => {
  it('reading-item は 0 件で案内が出る', async () => {
    readingServer()
    const { wrapper } = await open('/books/1')
    expect(wrapper.findAll(tid('reading-item'))).toHaveLength(0)
    expect(wrapper.text()).toContain('まだ読んだ記録はありません。')
  })
})

describe('AC-0003-16 読んだ記録を入力して記録する', () => {
  it('reading-item が増え、2 つの日付が書き表され、入力欄は空に戻る', async () => {
    const { calls } = readingServer()
    const { wrapper } = await open('/books/1')
    expect(wrapper.find(tid('reading-started')).attributes('type')).toBe('date')
    expect(wrapper.find(tid('reading-finished')).attributes('type')).toBe('date')
    await wrapper.find(tid('reading-started')).setValue('2026-02-01')
    await wrapper.find(tid('reading-finished')).setValue('2026-02-20')
    await wrapper.find(tid('reading-submit')).trigger('click')
    await flushPromises()
    const posts = calls.filter((c) => c.method === 'POST' && c.path === '/api/books/1/readings')
    expect(posts).toHaveLength(1)
    expect(posts[0].body).toEqual({ started: '2026-02-01', finished: '2026-02-20' })
    const items = wrapper.findAll(tid('reading-item'))
    expect(items).toHaveLength(1)
    expect(items[0].text()).toContain('2026年2月1日')
    expect(items[0].text()).toContain('2026年2月20日')
    expect(items[0].text()).not.toContain('読書中')
    expect((wrapper.find(tid('reading-started')).element as HTMLInputElement).value).toBe('')
    expect((wrapper.find(tid('reading-finished')).element as HTMLInputElement).value).toBe('')
    expect(wrapper.text()).not.toContain('まだ読んだ記録はありません。')
  })
})

describe('AC-0003-17 読書中', () => {
  it('reading-item に「読書中」と出る', async () => {
    readingServer([{ id: 1, book_id: 1, started: '2026-02-01', finished: null }])
    const { wrapper } = await open('/books/1')
    expect(wrapper.find(tid('reading-item')).text()).toContain('読書中')
  })
  it('読み終えた日が空のまま記録しようとして 409 のとき、API の理由をそのまま出す', async () => {
    const msg = '読書中の記録があるため、読み終えた日の無い記録は追加できません'
    const { calls } = readingServer(
      [{ id: 1, book_id: 1, started: '2026-02-01', finished: null }],
      { status: 409, error: msg },
    )
    const { wrapper } = await open('/books/1')
    await wrapper.find(tid('reading-started')).setValue('2026-03-01')
    await wrapper.find(tid('reading-submit')).trigger('click')
    await flushPromises()
    const post = calls.find((c) => c.method === 'POST')!
    expect(post.body).toEqual({ started: '2026-03-01' })
    expect(wrapper.find(tid('error-message')).text()).toBe(msg)
    expect(wrapper.findAll(tid('reading-item'))).toHaveLength(1)
  })
})

describe('AC-0003-18 読み終えた日をあとから入れる', () => {
  it('読み終えた日が入り、「読書中」と入力欄が消える', async () => {
    const { calls } = readingServer([{ id: 1, book_id: 1, started: '2026-02-01', finished: null }])
    const { wrapper } = await open('/books/1')
    const item = wrapper.find(tid('reading-item'))
    expect(item.find(tid('reading-finish-date')).attributes('type')).toBe('date')
    await item.find(tid('reading-finish-date')).setValue('2026-02-20')
    await item.find(tid('reading-finish-submit')).trigger('click')
    await flushPromises()
    const patches = calls.filter((c) => c.method === 'PATCH')
    expect(patches).toHaveLength(1)
    expect(patches[0].path).toBe('/api/readings/1')
    expect(patches[0].body).toEqual({ finished: '2026-02-20' })
    const after = wrapper.find(tid('reading-item'))
    expect(after.text()).toContain('2026年2月20日')
    expect(after.text()).not.toContain('読書中')
    expect(after.find(tid('reading-finish-date')).exists()).toBe(false)
  })
  it('読み終えた記録には、読み終えた日の入力が無い', async () => {
    readingServer([{ id: 1, book_id: 1, started: '2026-02-01', finished: '2026-02-20' }])
    const { wrapper } = await open('/books/1')
    expect(wrapper.find(tid('reading-finish-date')).exists()).toBe(false)
  })
})

describe('AC-0003-19 学んだことを書く', () => {
  it('その reading-item の中に note-item が増え、note-text は空に戻る', async () => {
    const { calls } = readingServer([
      { id: 1, book_id: 1, started: '2026-02-01', finished: null },
      { id: 2, book_id: 1, started: '2026-05-01', finished: '2026-05-10' },
    ])
    const { wrapper } = await open('/books/1')
    const items = wrapper.findAll(tid('reading-item'))
    await items[1].find(tid('note-text')).setValue('視点の置き方が学びだった')
    await items[1].find(tid('note-submit')).trigger('click')
    await flushPromises()
    const posts = calls.filter((c) => c.method === 'POST' && c.path === '/api/readings/2/notes')
    expect(posts).toHaveLength(1)
    expect(posts[0].body).toEqual({ text: '視点の置き方が学びだった' })
    const after = wrapper.findAll(tid('reading-item'))
    expect(after[1].findAll(tid('note-item'))).toHaveLength(1)
    expect(after[1].find(tid('note-item')).text()).toContain('視点の置き方が学びだった')
    expect(after[0].findAll(tid('note-item'))).toHaveLength(0)
    expect((after[1].find(tid('note-text')).element as HTMLInputElement).value).toBe('')
  })
  it('API が空の文章を断ったとき、その理由をそのまま出す', async () => {
    readingServer(
      [{ id: 1, book_id: 1, started: '2026-02-01', finished: null }],
      { status: 400, error: '学んだことを入力してください' },
    )
    const { wrapper } = await open('/books/1')
    await wrapper.find(tid('note-submit')).trigger('click')
    await flushPromises()
    expect(wrapper.find(tid('error-message')).text()).toBe('学んだことを入力してください')
    expect(wrapper.findAll(tid('note-item'))).toHaveLength(0)
  })
})

describe('AC-0003-20 並びと、学んだことが無いとき', () => {
  it('読み始めた日の古い順で、学んだことは各記録の中に記録した順に出る', async () => {
    readingServer([
      { id: 2, book_id: 1, started: '2026-02-01', finished: '2026-02-10', notes: [
        { id: 1, reading_id: 2, text: '甲' }, { id: 2, reading_id: 2, text: '乙' } ] },
      { id: 1, book_id: 1, started: '2026-05-01', finished: '2026-05-10' },
    ])
    const { wrapper } = await open('/books/1')
    const items = wrapper.findAll(tid('reading-item'))
    expect(items[0].text()).toContain('2026年2月1日')
    expect(items[1].text()).toContain('2026年5月1日')
    const notes = items[0].findAll(tid('note-item'))
    expect(notes.map((n) => n.text())).toEqual(['甲', '乙'])
    expect(items[0].text()).not.toContain('まだ学んだことはありません。')
    expect(items[1].text()).toContain('まだ学んだことはありません。')
  })
})

describe('AC-0003-18 読み終えた日の誤り', () => {
  it('API が断ったとき、その理由をそのまま出し、読書中のまま', async () => {
    readingServer(
      [{ id: 1, book_id: 1, started: '2026-02-01', finished: null }],
      { status: 400, error: '読み終えた日は読み始めた日以後の日付で入力してください' },
    )
    const { wrapper } = await open('/books/1')
    await wrapper.find(tid('reading-finish-date')).setValue('2026-01-01')
    await wrapper.find(tid('reading-finish-submit')).trigger('click')
    await flushPromises()
    expect(wrapper.find(tid('error-message')).text()).toBe('読み終えた日は読み始めた日以後の日付で入力してください')
    expect(wrapper.find(tid('reading-item')).text()).toContain('読書中')
  })
})

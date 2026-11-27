// FEAT-0002 買った記録（画面の受入基準）
import { afterEach, describe, expect, it, vi } from 'vitest'
import { fakeApi, flushPromises, open, tid, type Call } from './helpers'

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})

const BOOK = { id: 1, title: '吾輩は猫である', author: '夏目漱石', isbn: null }

/** 買った記録を覚える API */
function purchaseServer(initial: any[] = []) {
  const purchases = [...initial]
  const calls = fakeApi((c: Call) => {
    if (c.method === 'GET' && c.path === '/api/books/1')
      return { status: 200, body: { ...BOOK, purchases, readings: [] } }
    if (c.method === 'POST' && c.path === '/api/books/1/purchases') {
      const p = { id: purchases.length + 1, book_id: 1, ...c.body }
      purchases.push(p)
      purchases.sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0))
      return { status: 201, body: p }
    }
  })
  return { purchases, calls }
}

describe('AC-0002-07 買った記録が無いとき', () => {
  it('purchase-item は 0 件で案内が出る', async () => {
    purchaseServer()
    const { wrapper } = await open('/books/1')
    expect(wrapper.findAll(tid('purchase-item'))).toHaveLength(0)
    expect(wrapper.text()).toContain('まだ買った記録はありません。')
  })
})

describe('AC-0002-08 買った記録を入力して記録する', () => {
  it('purchase-item が増え、日付・場所・価格が書き表され、入力欄は空に戻る', async () => {
    const { calls } = purchaseServer()
    const { wrapper } = await open('/books/1')
    expect(wrapper.find(tid('purchase-date')).attributes('type')).toBe('date')
    expect(wrapper.find(tid('purchase-price')).attributes('type')).toBe('number')
    await wrapper.find(tid('purchase-date')).setValue('2026-03-05')
    await wrapper.find(tid('purchase-place')).setValue('神保町の書店')
    await wrapper.find(tid('purchase-price')).setValue('1500')
    await wrapper.find(tid('purchase-submit')).trigger('click')
    await flushPromises()
    const posts = calls.filter((c) => c.method === 'POST')
    expect(posts).toHaveLength(1)
    expect(posts[0].body).toEqual({ date: '2026-03-05', place: '神保町の書店', price: 1500 })
    const items = wrapper.findAll(tid('purchase-item'))
    expect(items).toHaveLength(1)
    expect(items[0].text()).toContain('2026年3月5日')
    expect(items[0].text()).toContain('神保町の書店')
    expect(items[0].text()).toContain('1,500 円')
    for (const id of ['purchase-date', 'purchase-place', 'purchase-price']) {
      expect((wrapper.find(tid(id)).element as HTMLInputElement).value).toBe('')
    }
    expect(wrapper.text()).not.toContain('まだ買った記録はありません。')
  })
})

describe('AC-0002-09 並びと金額の書き方', () => {
  it('価格にコンマが付き、場所が無いときは「場所の記録なし」と出る', async () => {
    purchaseServer([
      { id: 2, book_id: 1, date: '2026-01-10', place: '店', price: 800 },
      { id: 1, book_id: 1, date: '2026-03-05', place: null, price: 1234567 },
    ])
    const { wrapper } = await open('/books/1')
    const items = wrapper.findAll(tid('purchase-item'))
    expect(items).toHaveLength(2)
    expect(items[0].text()).toContain('2026年1月10日')
    expect(items[0].text()).toContain('800 円')
    expect(items[1].text()).toContain('2026年3月5日')
    expect(items[1].text()).toContain('1,234,567 円')
    expect(items[1].text()).toContain('場所の記録なし')
  })
  it('API が返した順（日付の古い順）のまま並べる', async () => {
    purchaseServer([
      { id: 2, book_id: 1, date: '2026-01-10', place: '店', price: 800 },
      { id: 1, book_id: 1, date: '2026-03-05', place: null, price: 1234567 },
    ])
    const { wrapper } = await open('/books/1')
    const items = wrapper.findAll(tid('purchase-item'))
    expect(items[0].text()).toContain('2026年1月10日')
    expect(items[1].text()).toContain('2026年3月5日')
  })
})

describe('AC-0002-10 誤りは API の日本語の理由をそのまま出す', () => {
  it('買った日が空のとき', async () => {
    const calls = fakeApi((c) => {
      if (c.method === 'GET') return { status: 200, body: { ...BOOK, purchases: [], readings: [] } }
      return { status: 400, body: { error: '買った日を入力してください' } }
    })
    const { wrapper } = await open('/books/1')
    await wrapper.find(tid('purchase-price')).setValue('100')
    await wrapper.find(tid('purchase-submit')).trigger('click')
    await flushPromises()
    const posts = calls.filter((c) => c.method === 'POST')
    expect(posts).toHaveLength(1)
    expect(posts[0].body).toEqual({ price: 100 })
    expect(wrapper.find(tid('error-message')).text()).toBe('買った日を入力してください')
    expect(wrapper.findAll(tid('purchase-item'))).toHaveLength(0)
  })
})

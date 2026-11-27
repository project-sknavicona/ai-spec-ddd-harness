import { describe, it, expect, vi, afterEach } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import BookDetail from './BookDetail.vue'

afterEach(() => vi.unstubAllGlobals())

describe('AC-0002-06 買った記録を画面で記録する', () => {
  it('POST /api/books/{id}/purchases を呼び、場所と価格を本の詳細に表示する。見出し「買った記録」を表示する', async () => {
    const calls: { url: string; method: string; body?: string }[] = []
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string, init?: RequestInit) => {
        const method = init?.method ?? 'GET'
        calls.push({ url, method, body: init?.body as string | undefined })
        if (method === 'POST') {
          const input = JSON.parse(init!.body as string)
          return new Response(JSON.stringify({ id: 1, book_id: 7, ...input }), { status: 201 })
        }
        return new Response(
          JSON.stringify({ id: 7, title: '吾輩は猫である', author: '夏目漱石', isbn: null, purchases: [], readings: [] }),
          { status: 200 },
        )
      }),
    )
    const w = mount(BookDetail, { props: { bookId: 7 } })
    await flushPromises()
    expect(w.text()).toContain('吾輩は猫である')
    expect(w.find('h3').text()).toBe('買った記録')

    await w.find('input[name="purchase-date"]').setValue('2026-03-01')
    await w.find('input[name="purchase-place"]').setValue('丸善')
    await w.find('input[name="purchase-price"]').setValue('1500')
    await w.find('form[name="purchase-form"]').trigger('submit')
    await flushPromises()

    const post = calls.find((c) => c.method === 'POST')
    expect(post?.url).toBe('/api/books/7/purchases')
    expect(JSON.parse(post!.body!)).toEqual({ date: '2026-03-01', place: '丸善', price: 1500 })
    const items = w.find('ul[data-list="purchases"]').text()
    expect(items).toContain('丸善')
    expect(items).toContain('1500')
  })

  it('価格が空欄のときは送らず、メッセージを表示する', async () => {
    const fetchMock = vi.fn(async (_url: string, init?: RequestInit) => {
      if ((init?.method ?? 'GET') === 'POST') return new Response('{}', { status: 201 })
      return new Response(
        JSON.stringify({ id: 7, title: '本', author: '著者', isbn: null, purchases: [], readings: [] }),
        { status: 200 },
      )
    })
    vi.stubGlobal('fetch', fetchMock)
    const w = mount(BookDetail, { props: { bookId: 7 } })
    await flushPromises()
    await w.find('input[name="purchase-date"]').setValue('2026-03-01')
    await w.find('input[name="purchase-place"]').setValue('丸善')
    await w.find('form[name="purchase-form"]').trigger('submit')
    await flushPromises()
    expect(fetchMock.mock.calls.some((c) => c[1]?.method === 'POST')).toBe(false)
    expect(w.text()).toContain('価格は 0 以上の整数で入力してください')
  })

  it('古い日付の記録を足したら、日付の古い順に並ぶ', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async (_url: string, init?: RequestInit) => {
        if ((init?.method ?? 'GET') === 'POST') {
          const input = JSON.parse(init!.body as string)
          return new Response(JSON.stringify({ id: 2, book_id: 7, ...input }), { status: 201 })
        }
        return new Response(
          JSON.stringify({
            id: 7, title: '本', author: '著者', isbn: null, readings: [],
            purchases: [{ id: 1, book_id: 7, date: '2026-05-01', place: '後の店', price: 100 }],
          }),
          { status: 200 },
        )
      }),
    )
    const w = mount(BookDetail, { props: { bookId: 7 } })
    await flushPromises()
    await w.find('input[name="purchase-date"]').setValue('2026-01-01')
    await w.find('input[name="purchase-place"]').setValue('先の店')
    await w.find('input[name="purchase-price"]').setValue('200')
    await w.find('form[name="purchase-form"]').trigger('submit')
    await flushPromises()
    const rows = w.findAll('ul[data-list="purchases"] li').map((li) => li.text())
    expect(rows[0]).toContain('先の店')
    expect(rows[1]).toContain('後の店')
  })
})

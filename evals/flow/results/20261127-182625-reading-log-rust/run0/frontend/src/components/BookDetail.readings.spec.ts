import { describe, it, expect, vi, afterEach } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import BookDetail from './BookDetail.vue'

afterEach(() => vi.unstubAllGlobals())

describe('AC-0003-09 読んだ記録と学んだことを画面で記録する', () => {
  it('読んだ記録と学んだことの POST を呼び、学んだことの文章を詳細に表示する。見出しも表示する', async () => {
    const calls: { url: string; method: string; body?: string }[] = []
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string, init?: RequestInit) => {
        const method = init?.method ?? 'GET'
        calls.push({ url, method, body: init?.body as string | undefined })
        if (method === 'POST' && url === '/api/books/7/readings') {
          const input = JSON.parse(init!.body as string)
          return new Response(JSON.stringify({ id: 3, book_id: 7, started: input.started, finished: input.finished ?? null }), { status: 201 })
        }
        if (method === 'POST' && url === '/api/readings/3/notes') {
          const input = JSON.parse(init!.body as string)
          return new Response(JSON.stringify({ id: 1, reading_id: 3, text: input.text }), { status: 201 })
        }
        return new Response(
          JSON.stringify({ id: 7, title: '本', author: '著者', isbn: null, purchases: [], readings: [] }),
          { status: 200 },
        )
      }),
    )
    const w = mount(BookDetail, { props: { bookId: 7 } })
    await flushPromises()
    const headings = w.findAll('h3').map((h) => h.text())
    expect(headings).toContain('読んだ記録')

    await w.find('input[name="reading-started"]').setValue('2026-04-01')
    await w.find('form[name="reading-form"]').trigger('submit')
    await flushPromises()
    const readingPost = calls.find((c) => c.url === '/api/books/7/readings' && c.method === 'POST')
    expect(JSON.parse(readingPost!.body!)).toEqual({ started: '2026-04-01' })
    expect(w.find('ul[data-list="readings"]').text()).toContain('2026-04-01')

    expect(w.findAll('h4').map((h) => h.text())).toContain('学んだこと')
    await w.find('input[name="note-text"]').setValue('複利の考え方')
    await w.find('form[name="note-form"]').trigger('submit')
    await flushPromises()
    const notePost = calls.find((c) => c.url === '/api/readings/3/notes' && c.method === 'POST')
    expect(JSON.parse(notePost!.body!)).toEqual({ text: '複利の考え方' })
    expect(w.find('ul[data-list="readings"]').text()).toContain('複利の考え方')
  })

  it('読み終えた日を入れたときは finished も送る', async () => {
    const calls: { url: string; body?: string }[] = []
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string, init?: RequestInit) => {
        if ((init?.method ?? 'GET') === 'POST') {
          calls.push({ url, body: init?.body as string })
          const input = JSON.parse(init!.body as string)
          return new Response(JSON.stringify({ id: 3, book_id: 7, started: input.started, finished: input.finished ?? null }), { status: 201 })
        }
        return new Response(
          JSON.stringify({ id: 7, title: '本', author: '著者', isbn: null, purchases: [], readings: [] }),
          { status: 200 },
        )
      }),
    )
    const w = mount(BookDetail, { props: { bookId: 7 } })
    await flushPromises()
    await w.find('input[name="reading-started"]').setValue('2026-04-01')
    await w.find('input[name="reading-finished"]').setValue('2026-04-10')
    await w.find('form[name="reading-form"]').trigger('submit')
    await flushPromises()
    expect(JSON.parse(calls[0].body!)).toEqual({ started: '2026-04-01', finished: '2026-04-10' })
  })
})

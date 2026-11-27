import { describe, it, expect, vi, afterEach } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import BookList from './BookList.vue'

type Call = { url: string; method: string; body?: string }

function stubFetch(postStatus: number) {
  const calls: Call[] = []
  const books: unknown[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      const method = init?.method ?? 'GET'
      calls.push({ url, method, body: init?.body as string | undefined })
      if (method === 'POST') {
        if (postStatus !== 201) {
          return new Response(JSON.stringify({ error: '誤り' }), { status: postStatus })
        }
        const input = JSON.parse(init!.body as string)
        const book = { id: books.length + 1, title: input.title, author: input.author, isbn: null }
        books.push(book)
        return new Response(JSON.stringify(book), { status: 201 })
      }
      return new Response(JSON.stringify(books), { status: 200 })
    }),
  )
  return calls
}

afterEach(() => vi.unstubAllGlobals())

describe('AC-0001-12 本を登録すると一覧に表示される', () => {
  it('POST /api/books を呼び、題名を一覧に出し、日本語の見出しとボタンを表示する', async () => {
    const calls = stubFetch(201)
    const w = mount(BookList)
    await flushPromises()
    expect(w.text()).toContain('本の一覧')
    expect(w.find('button[type="submit"]').text()).toBe('登録')

    await w.find('input[name="title"]').setValue('吾輩は猫である')
    await w.find('input[name="author"]').setValue('夏目漱石')
    await w.find('form').trigger('submit')
    await flushPromises()

    const post = calls.find((c) => c.method === 'POST')
    expect(post?.url).toBe('/api/books')
    expect(JSON.parse(post!.body!)).toMatchObject({ title: '吾輩は猫である', author: '夏目漱石' })
    expect(w.find('ul').text()).toContain('吾輩は猫である')
  })
})

describe('AC-0001-17 登録に失敗したとき', () => {
  it('一覧は増えず、「登録できませんでした」を表示する', async () => {
    stubFetch(400)
    const w = mount(BookList)
    await flushPromises()
    await w.find('input[name="title"]').setValue('空の題名')
    await w.find('input[name="author"]').setValue('誰か')
    await w.find('form').trigger('submit')
    await flushPromises()

    expect(w.findAll('li').length).toBe(0)
    expect(w.text()).toContain('登録できませんでした')
  })
})

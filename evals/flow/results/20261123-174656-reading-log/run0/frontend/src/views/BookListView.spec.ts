import { afterEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { installFetch } from '../testing/fetch'
import { mountAt } from '../testing/mount'

afterEach(() => vi.unstubAllGlobals())

const bookA = { id: 1, title: '吾輩は猫である', author: '夏目漱石', isbn: '' }
const bookB = { id: 2, title: '坊っちゃん', author: '夏目漱石', isbn: '9784101010014' }

async function fillAndRegister(wrapper: Awaited<ReturnType<typeof mountAt>>['wrapper'], title: string, author: string, isbn: string) {
  await wrapper.find('input[name="title"]').setValue(title)
  await wrapper.find('input[name="author"]').setValue(author)
  await wrapper.find('input[name="isbn"]').setValue(isbn)
  await wrapper.find('[data-testid="register-form"]').trigger('submit')
  await flushPromises()
}

describe('本の一覧画面', () => {
  it('AC-0005-01 本を API が返した順に表示し、日本語の見出しとフォームを示す', async () => {
    // 題名の五十音順・id 順の逆（B、A）で返して、画面が並べ替えず、API が返した順に出すことを確かめる
    installFetch(() => ({ status: 200, json: [bookB, bookA] }))
    const { wrapper } = await mountAt('/')
    expect(wrapper.find('h1').text()).toBe('本の一覧')
    const items = wrapper.findAll('[data-testid="book-item"]')
    expect(items).toHaveLength(2)
    expect(items[0].text()).toContain('坊っちゃん')
    expect(items[0].text()).toContain('夏目漱石')
    expect(items[1].text()).toContain('吾輩は猫である')
    const form = wrapper.find('[data-testid="register-form"]').text()
    expect(form).toContain('題名')
    expect(form).toContain('著者')
    expect(form).toContain('ISBN')
    expect(wrapper.find('[data-testid="register-form"] button').text()).toBe('登録')
  })

  it('AC-0005-02 本が無ければ「まだ本がありません」と表示する', async () => {
    installFetch(() => ({ status: 200, json: [] }))
    const { wrapper } = await mountAt('/')
    expect(wrapper.text()).toContain('まだ本がありません')
    expect(wrapper.findAll('[data-testid="book-item"]')).toHaveLength(0)
  })

  it('AC-0005-03 登録すると POST され、一覧を読み直して API が返した順に表示し、フォームが空に戻る', async () => {
    const newBook = { id: 3, title: '三四郎', author: '夏目漱石', isbn: '' }
    let registered = false
    const calls = installFetch((c) => {
      if (c.method === 'POST') {
        registered = true
        return { status: 201, json: newBook }
      }
      // 登録のあとの一覧は、新しい本を先頭にして返す（画面が末尾に足していないことを確かめる）
      return { status: 200, json: registered ? [newBook, bookA] : [bookA] }
    })
    const { wrapper } = await mountAt('/')
    await fillAndRegister(wrapper, '三四郎', '夏目漱石', '')
    const post = calls.find((c) => c.method === 'POST')!
    expect(post.url).toBe('/api/books')
    expect(post.body).toEqual({ title: '三四郎', author: '夏目漱石' })
    expect(calls.filter((c) => c.method === 'GET')).toHaveLength(2)
    const items = wrapper.findAll('[data-testid="book-item"]')
    expect(items).toHaveLength(2)
    expect(items[0].text()).toContain('三四郎')
    expect(items[1].text()).toContain('吾輩は猫である')
    expect((wrapper.find('input[name="title"]').element as HTMLInputElement).value).toBe('')
    expect((wrapper.find('input[name="author"]').element as HTMLInputElement).value).toBe('')
    expect((wrapper.find('input[name="isbn"]').element as HTMLInputElement).value).toBe('')
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
  })

  it('AC-0005-03 ISBN を入れたときは isbn を送る', async () => {
    const calls = installFetch((c) =>
      c.method === 'POST' ? { status: 201, json: bookB } : { status: 200, json: [] },
    )
    const { wrapper } = await mountAt('/')
    await fillAndRegister(wrapper, '坊っちゃん', '夏目漱石', '978-4-10-101001-4')
    expect(calls.find((c) => c.method === 'POST')!.body).toEqual({
      title: '坊っちゃん',
      author: '夏目漱石',
      isbn: '978-4-10-101001-4',
    })
  })

  it('AC-0005-04 ISBN が空なら、本文に isbn を含めない', async () => {
    const calls = installFetch((c) =>
      c.method === 'POST' ? { status: 201, json: bookA } : { status: 200, json: [] },
    )
    const { wrapper } = await mountAt('/')
    await fillAndRegister(wrapper, '吾輩は猫である', '夏目漱石', '')
    const post = calls.find((c) => c.method === 'POST')!
    expect(Object.keys(post.body as object)).not.toContain('isbn')
  })

  it('AC-0005-05 題名が空なら API を呼ばず、日本語で示す', async () => {
    const calls = installFetch(() => ({ status: 200, json: [] }))
    const { wrapper } = await mountAt('/')
    await fillAndRegister(wrapper, '', '夏目漱石', '')
    expect(calls.filter((c) => c.method === 'POST')).toHaveLength(0)
    expect(wrapper.find('[role="alert"]').text()).toContain('題名を入れてください')
  })

  it('AC-0005-05 著者が空なら API を呼ばず、日本語で示す', async () => {
    const calls = installFetch(() => ({ status: 200, json: [] }))
    const { wrapper } = await mountAt('/')
    await fillAndRegister(wrapper, '吾輩は猫である', '', '')
    expect(calls.filter((c) => c.method === 'POST')).toHaveLength(0)
    expect(wrapper.find('[role="alert"]').text()).toContain('著者を入れてください')
  })

  it('AC-0005-05 空白だけの題名は、画面では調べず、API に送って 400 の文言を示す', async () => {
    const calls = installFetch((c) => (c.method === 'POST' ? { status: 400, json: { error: 'invalid_input' } } : { status: 200, json: [] }))
    const { wrapper } = await mountAt('/')
    await fillAndRegister(wrapper, '   ', '夏目漱石', '')
    const post = calls.find((c) => c.method === 'POST')!
    expect(post.body).toEqual({ title: '   ', author: '夏目漱石' })
    expect(wrapper.find('[role="alert"]').text()).toContain('入力を確かめてください')
  })

  it('AC-0005-04 空白だけの ISBN は、そのまま送る（画面は調べない）', async () => {
    const calls = installFetch((c) => (c.method === 'POST' ? { status: 400, json: { error: 'isbn_invalid' } } : { status: 200, json: [] }))
    const { wrapper } = await mountAt('/')
    await fillAndRegister(wrapper, '坊っちゃん', '夏目漱石', ' ')
    expect(calls.find((c) => c.method === 'POST')!.body).toEqual({ title: '坊っちゃん', author: '夏目漱石', isbn: ' ' })
  })

  it('AC-0005-06 本の題名を押すと、その本の詳細を求めて、本の画面に切り替わる', async () => {
    const calls = installFetch((c) =>
      c.url === '/api/books' ? { status: 200, json: [bookA] } : { status: 200, json: { ...bookA, purchases: [], readings: [] } },
    )
    const { wrapper, router } = await mountAt('/')
    await wrapper.find('[data-testid="book-item"] a').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.fullPath).toBe('/books/1')
    expect(calls.some((c) => c.method === 'GET' && c.url === '/api/books/1')).toBe(true)
    expect(wrapper.text()).toContain('吾輩は猫である')
    expect(wrapper.text()).toContain('夏目漱石')
  })

  it('AC-0005-17 ISBN の二重登録は、日本語で示し、入力を消さない', async () => {
    installFetch((c) => (c.method === 'POST' ? { status: 400, json: { error: 'isbn_duplicate' } } : { status: 200, json: [] }))
    const { wrapper } = await mountAt('/')
    await fillAndRegister(wrapper, '坊っちゃん', '夏目漱石', '9784101010014')
    expect(wrapper.find('[role="alert"]').text()).toContain('この ISBN の本はすでに登録されています')
    expect((wrapper.find('input[name="title"]').element as HTMLInputElement).value).toBe('坊っちゃん')
    expect((wrapper.find('input[name="isbn"]').element as HTMLInputElement).value).toBe('9784101010014')
  })

  it('AC-0005-18 ISBN の誤りは、日本語で示し、入力を消さない', async () => {
    installFetch((c) => (c.method === 'POST' ? { status: 400, json: { error: 'isbn_invalid' } } : { status: 200, json: [] }))
    const { wrapper } = await mountAt('/')
    await fillAndRegister(wrapper, '坊っちゃん', '夏目漱石', '978-4-10-101001-5')
    expect(wrapper.find('[role="alert"]').text()).toContain('ISBN が正しくありません')
    expect((wrapper.find('input[name="isbn"]').element as HTMLInputElement).value).toBe('978-4-10-101001-5')
  })

  it('AC-0005-19 そのほかの 400 は「入力を確かめてください」と示し、入力を消さない', async () => {
    installFetch((c) => (c.method === 'POST' ? { status: 400, json: { error: 'invalid_input' } } : { status: 200, json: [] }))
    const { wrapper } = await mountAt('/')
    await fillAndRegister(wrapper, '坊っちゃん', '夏目漱石', '')
    expect(wrapper.find('[role="alert"]').text()).toContain('入力を確かめてください')
    expect((wrapper.find('input[name="title"]').element as HTMLInputElement).value).toBe('坊っちゃん')
  })

  it('AC-0005-26 一覧の読み込みが 5xx でも、日本語で示す', async () => {
    installFetch(() => ({ status: 503, json: { error: 'internal' } }))
    const { wrapper } = await mountAt('/')
    expect(wrapper.find('[role="alert"]').text()).toContain('通信に失敗しました。もう一度お試しください')
  })

  it('一覧の読み込みが 4xx のときは、本の画面の文言ではなく、一覧の文言を示す', async () => {
    installFetch(() => ({ status: 404, json: { error: 'not_found' } }))
    const { wrapper } = await mountAt('/')
    expect(wrapper.find('[role="alert"]').text()).toContain('本の一覧を読み込めませんでした')
    expect(wrapper.find('[role="alert"]').text()).not.toContain('本が見つかりません')
  })

  it('登録の応答が JSON でないときは、画面を壊さず、日本語で示す', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => new Response('<html>', { status: 200 })))
    const { wrapper } = await mountAt('/')
    expect(wrapper.find('[role="alert"]').text()).toContain('通信に失敗しました。もう一度お試しください')
  })

  it('AC-0005-26 通信の失敗と 5xx は、日本語で示す', async () => {
    installFetch(() => 'network')
    const { wrapper } = await mountAt('/')
    expect(wrapper.find('[role="alert"]').text()).toContain('通信に失敗しました。もう一度お試しください')
    vi.unstubAllGlobals()
    installFetch((c) => (c.method === 'POST' ? { status: 500, json: { error: 'internal' } } : { status: 200, json: [] }))
    const second = await mountAt('/')
    await fillAndRegister(second.wrapper, '坊っちゃん', '夏目漱石', '')
    expect(second.wrapper.find('[role="alert"]').text()).toContain('通信に失敗しました。もう一度お試しください')
  })
})

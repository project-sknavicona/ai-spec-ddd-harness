// FEAT-0005 画面全体のつなぎ（App）
import { describe, it, expect, vi, afterEach } from 'vitest'
import { mount, enableAutoUnmount, flushPromises } from '@vue/test-utils'
import App from '../src/App.vue'

enableAutoUnmount(afterEach)

/** fetch の偽物を差し込み、App が本物の HTTP 層を通ることを確かめる。 */
function stubFetch(handlers: Record<string, () => Response>) {
  const calls: string[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string, init?: RequestInit) => {
      const key = `${init?.method ?? 'GET'} ${url}`
      calls.push(key)
      const h = handlers[key]
      return h ? h() : new Response('{}', { status: 404 })
    }),
  )
  return calls
}

const json = (v: unknown, status = 200) => new Response(JSON.stringify(v), { status })
const book = { id: 1, title: '吾輩は猫である', author: '夏目漱石', isbn: null }
const detail = { ...book, purchases: [], readings: [] }

describe('App', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('AC-0005-04 本を選ぶと、その本の履歴の画面が開く', async () => {
    const calls = stubFetch({
      'GET /api/books': () => json([book]),
      'GET /api/books/1': () => json(detail),
    })
    const w = mount(App, { attachTo: document.body })
    await flushPromises()
    expect(w.text()).not.toContain('の履歴')
    await w.find('[data-testid="open"]').trigger('click')
    await flushPromises()
    expect(calls).toContain('GET /api/books/1')
    expect(w.text()).toContain('吾輩は猫である（夏目漱石）の履歴')
  })

  it('AC-0005-08 開いている本を削除したら、履歴の画面を閉じる', async () => {
    stubFetch({
      'GET /api/books': () => json([book]),
      'GET /api/books/1': () => json(detail),
      'DELETE /api/books/1': () => new Response(null, { status: 204 }),
    })
    const w = mount(App, { attachTo: document.body })
    await flushPromises()
    await w.find('[data-testid="open"]').trigger('click')
    await flushPromises()
    await w.find('[data-testid="delete"]').trigger('click')
    await flushPromises()
    expect(w.text()).not.toContain('の履歴')
    expect(w.text()).toContain('本がまだありません')
  })

  it('別の本を開いたとき、前の本の入力値は残らない', async () => {
    const other = { id: 2, title: '坊っちゃん', author: '夏目漱石', isbn: null }
    stubFetch({
      'GET /api/books': () => json([book, other]),
      'GET /api/books/1': () => json(detail),
      'GET /api/books/2': () => json({ ...other, purchases: [], readings: [] }),
    })
    const w = mount(App, { attachTo: document.body })
    await flushPromises()
    await w.findAll('[data-testid="open"]')[0].trigger('click')
    await flushPromises()
    await w.find('[data-testid="purchase-place"]').setValue('丸善')
    await w.findAll('[data-testid="open"]')[1].trigger('click')
    await flushPromises()
    expect((w.find('[data-testid="purchase-place"]').element as HTMLInputElement).value).toBe('')
  })
})

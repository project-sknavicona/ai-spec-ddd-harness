// FEAT-0005 画面の質と誤りの知らせ方（画面の受入基準）
import { describe, it, expect, afterEach, vi } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { mount, flushPromises } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import App from './App.vue'
import { createAppRouter } from './router'
import { clearError } from './state'
import { installFakeBackend, type FakeBook } from './fakeBackend'

const books: FakeBook[] = [{ id: 1, title: '本', author: '著者', isbn: null, purchases: [], readings: [] }]

async function open(path: string, initial: FakeBook[] = books) {
  clearError()
  const backend = installFakeBackend(initial)
  const router = createAppRouter(createMemoryHistory())
  router.push(path)
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return { wrapper, router, backend }
}

afterEach(() => vi.restoreAllMocks())

describe('FEAT-0005', () => {
  it('AC-0005-01 どの画面でも nav-books は本の一覧へ、nav-stats は年ごとの集計へ移る', async () => {
    for (const start of ['/', '/books/1', '/stats']) {
      const { wrapper, router } = await open(start)
      await wrapper.find('[data-testid="nav-stats"]').trigger('click')
      await flushPromises()
      expect(router.currentRoute.value.path).toBe('/stats')
      await wrapper.find('[data-testid="nav-books"]').trigger('click')
      await flushPromises()
      expect(router.currentRoute.value.path).toBe('/')
      wrapper.unmount()
    }
  })

  it('AC-0005-02 題名が空なら error-message に出て、うまくいくと消える', async () => {
    const { wrapper } = await open('/', [])
    expect(wrapper.find('[data-testid="error-message"]').exists()).toBe(false)
    await wrapper.find('[data-testid="book-author"]').setValue('著者')
    await wrapper.find('[data-testid="book-submit"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-testid="error-message"]').text()).toContain('題名')
    await wrapper.find('[data-testid="book-title"]').setValue('題名')
    await wrapper.find('[data-testid="book-submit"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-testid="error-message"]').exists()).toBe(false)
  })

  it('AC-0005-03 ISBN の検査用の数字が合わないと、日本語で出る', async () => {
    const { wrapper } = await open('/', [])
    await wrapper.find('[data-testid="book-title"]').setValue('題名')
    await wrapper.find('[data-testid="book-author"]').setValue('著者')
    await wrapper.find('[data-testid="book-isbn"]').setValue('9780306406158')
    await wrapper.find('[data-testid="book-submit"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-testid="error-message"]').text()).toBe('ISBN のチェックディジットが合いません')
  })

  it('AC-0005-05 バックエンドに繋がらないとき、通信できなかったことが日本語で出る', async () => {
    const { wrapper } = await open('/', [])
    globalThis.fetch = (async () => {
      throw new TypeError('Failed to fetch')
    }) as typeof fetch
    await wrapper.find('[data-testid="book-title"]').setValue('題名')
    await wrapper.find('[data-testid="book-author"]').setValue('著者')
    await wrapper.find('[data-testid="book-submit"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-testid="error-message"]').text()).toBe('サーバーに接続できませんでした')
  })

  it('AC-0005-05 本の一覧・本の画面・集計の画面でも、繋がらないことが日本語で出る', async () => {
    const down = (async () => {
      throw new TypeError('Failed to fetch')
    }) as typeof fetch
    const list = await open('/', [])
    globalThis.fetch = down
    list.wrapper.unmount()
    const l = await open('/')
    expect(l.wrapper.find('[data-testid="error-message"]').exists()).toBe(false)
    l.wrapper.unmount()
    // 読み込みの失敗
    installFakeBackend()
    globalThis.fetch = down
    for (const path of ['/', '/books/1']) {
      clearError()
      const router = createAppRouter(createMemoryHistory())
      router.push(path)
      await router.isReady()
      const w = mount(App, { global: { plugins: [router] }, attachTo: document.body })
      await flushPromises()
      expect(w.find('[data-testid="error-message"]').text()).toBe('サーバーに接続できませんでした')
      w.unmount()
    }
    // 集計の送信の失敗
    const s = await open('/stats')
    globalThis.fetch = down
    await s.wrapper.find('[data-testid="stats-submit"]').trigger('click')
    await flushPromises()
    expect(s.wrapper.find('[data-testid="error-message"]').text()).toBe('サーバーに接続できませんでした')
    s.wrapper.unmount()
    // 本の画面の送信の失敗
    const d = await open('/books/1')
    globalThis.fetch = down
    await d.wrapper.find('[data-testid="purchase-submit"]').trigger('click')
    await flushPromises()
    expect(d.wrapper.find('[data-testid="error-message"]').text()).toBe('サーバーに接続できませんでした')
    d.wrapper.unmount()
  })

  it('AC-0005-07 本が見つからない画面でも h1 は 1 つある', async () => {
    const { wrapper } = await open('/books/99')
    expect(wrapper.find('[data-testid="error-message"]').text()).toContain('見つかりません')
    expect(wrapper.findAll('h1').length).toBe(1)
  })

  it('AC-0005-06 viewport の指定と、幅を固定しない CSS がある', () => {
    const html = readFileSync(resolve(process.cwd(), 'index.html'), 'utf8')
    expect(html).toMatch(/<meta[^>]+name="viewport"[^>]+width=device-width/)
    const css = readFileSync(resolve(process.cwd(), 'src/style.css'), 'utf8')
    expect(css).toMatch(/max-width:\s*\d+px/)
    for (const m of css.matchAll(/(?:^|[;{\s])(?:min-width|width):\s*(\d+)px/g)) {
      expect(Number(m[1])).toBeLessThanOrEqual(480)
    }
    expect(css).toMatch(/overflow-wrap:\s*anywhere|word-break:\s*break-all/)
  })

  it('AC-0005-07 画面ごとに h1 が 1 つあり、一覧は ul で出る', async () => {
    const full: FakeBook[] = [{
      id: 1, title: '本', author: '著者', isbn: null,
      purchases: [{ id: 1, book_id: 1, date: '2026-03-05', place: '書店', price: 1 }],
      readings: [{ id: 1, book_id: 1, started: '2026-04-01', finished: null, notes: [] }],
    }]
    for (const path of ['/', '/books/1', '/stats']) {
      const { wrapper } = await open(path, full)
      expect(wrapper.findAll('h1').length).toBe(1)
      wrapper.unmount()
    }
    const list = await open('/', full)
    expect(list.wrapper.find('ul > [data-testid="book-item"]').exists()).toBe(true)
    list.wrapper.unmount()
    const detail = await open('/books/1', full)
    expect(detail.wrapper.find('ul > [data-testid="purchase-item"]').exists()).toBe(true)
    expect(detail.wrapper.find('ul > [data-testid="reading-item"]').exists()).toBe(true)
  })
})

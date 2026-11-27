// FEAT-0001 本の登録・一覧・削除（画面の受入基準）
import { describe, it, expect, afterEach, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import App from './App.vue'
import { routes } from './router'
import { installFakeBackend, type FakeBook } from './fakeBackend'

async function open(path: string, initial: FakeBook[] = []) {
  const backend = installFakeBackend(initial)
  const router = createRouter({ history: createMemoryHistory(), routes })
  router.push(path)
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return { wrapper, router, backend }
}

const book = (id: number, title: string, isbn: string | null = null): FakeBook => ({
  id, title, author: '著者', isbn, purchases: [], readings: [],
})

afterEach(() => vi.restoreAllMocks())

describe('FEAT-0001', () => {
  it('AC-0001-07 本が 1 冊も無いとき empty-state が出て、登録すると消える', async () => {
    const { wrapper } = await open('/')
    expect(wrapper.find('[data-testid="empty-state"]').exists()).toBe(true)
    expect(wrapper.find('[data-testid="empty-state"]').text()).toContain('登録')
    expect(wrapper.findAll('[data-testid="book-item"]').length).toBe(0)
    await wrapper.find('[data-testid="book-title"]').setValue('吾輩は猫である')
    await wrapper.find('[data-testid="book-author"]').setValue('夏目漱石')
    await wrapper.find('[data-testid="book-submit"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-testid="empty-state"]').exists()).toBe(false)
    expect(wrapper.findAll('[data-testid="book-item"]').length).toBe(1)
  })

  it('AC-0001-08 book-item を押すと本の画面へ移り、題名と ISBN が出る', async () => {
    const { wrapper, router } = await open('/', [book(1, '一冊目'), book(2, '二冊目', '9780306406157')])
    await wrapper.findAll('[data-testid="book-item"]')[1].trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/books/2')
    expect(wrapper.find('[data-testid="book-detail-title"]').text()).toContain('二冊目')
    expect(wrapper.find('[data-testid="book-detail-isbn"]').text()).toContain('9780306406157')
  })

  it('AC-0001-09 確認で「はい」なら本が消え、一覧に戻る', async () => {
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    const { wrapper, router, backend } = await open('/books/1', [book(1, '間違えた本')])
    await wrapper.find('[data-testid="book-delete"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/')
    expect(backend.books.length).toBe(0)
    expect(wrapper.findAll('[data-testid="book-item"]').length).toBe(0)
  })

  it('AC-0001-10 確認で「いいえ」なら何も消えない', async () => {
    vi.spyOn(window, 'confirm').mockReturnValue(false)
    const { wrapper, router, backend } = await open('/books/1', [book(1, '残す本')])
    await wrapper.find('[data-testid="book-delete"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/books/1')
    expect(backend.books.length).toBe(1)
    expect(backend.calls.some((c) => c.startsWith('DELETE'))).toBe(false)
  })

  it('AC-0001-11 記録のある本は消せず、error-message に日本語で出る', async () => {
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    const withRecord = { ...book(1, '記録のある本'), purchases: [{ id: 1, book_id: 1, date: '2026-03-05', place: '書店', price: 1500 }] }
    const { wrapper, backend } = await open('/books/1', [withRecord])
    await wrapper.find('[data-testid="book-delete"]').trigger('click')
    await flushPromises()
    expect(backend.books.length).toBe(1)
    expect(wrapper.find('[data-testid="error-message"]').text()).toContain('消せません')
  })

  it('AC-0001-11 読んだ記録だけがある本も消せず、error-message に出る', async () => {
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    const withReading = { ...book(1, '読んだ本'), readings: [{ id: 1, book_id: 1, started: '2026-04-01', finished: null, notes: [] }] }
    const { wrapper, backend } = await open('/books/1', [withReading])
    await wrapper.find('[data-testid="book-delete"]').trigger('click')
    await flushPromises()
    expect(backend.books.length).toBe(1)
    expect(wrapper.find('[data-testid="error-message"]').text()).toContain('消せません')
  })

  it('AC-0001-13 ISBN の無い本の book-detail-isbn は「なし」と出る。空白だけの ISBN で登録しても ISBN の無い本になる', async () => {
    const { wrapper, router } = await open('/')
    await wrapper.find('[data-testid="book-title"]').setValue('題名')
    await wrapper.find('[data-testid="book-author"]').setValue('著者')
    await wrapper.find('[data-testid="book-isbn"]').setValue('   ')
    await wrapper.find('[data-testid="book-submit"]').trigger('click')
    await flushPromises()
    await wrapper.find('[data-testid="book-item"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/books/1')
    expect(wrapper.find('[data-testid="book-detail-isbn"]').text()).toBe('なし')
  })
})

// FEAT-0003 読んだ記録と学んだこと（画面の受入基準）
import { describe, it, expect, afterEach, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import App from './App.vue'
import { routes } from './router'
import { installFakeBackend, type FakeBook } from './fakeBackend'

async function openBook(initial?: Partial<FakeBook>) {
  const backend = installFakeBackend([
    { id: 1, title: '本', author: '著者', isbn: null, purchases: [], readings: [], ...initial },
  ])
  const router = createRouter({ history: createMemoryHistory(), routes })
  router.push('/books/1')
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return { wrapper, backend }
}

type W = Awaited<ReturnType<typeof openBook>>['wrapper']

async function recordReading(wrapper: W, started: string, finished: string) {
  await wrapper.find('[data-testid="reading-started"]').setValue(started)
  await wrapper.find('[data-testid="reading-finished"]').setValue(finished)
  await wrapper.find('[data-testid="reading-submit"]').trigger('click')
  await flushPromises()
}

afterEach(() => vi.restoreAllMocks())

describe('FEAT-0003', () => {
  it('AC-0003-10 reading-item が増え、日付が日本の年月日で出る。読み終えた日が無ければ「読書中」と出る', async () => {
    const { wrapper } = await openBook()
    await recordReading(wrapper, '2026-04-01', '2026-04-10')
    let items = wrapper.findAll('[data-testid="reading-item"]')
    expect(items.length).toBe(1)
    expect(items[0].text()).toContain('2026年4月1日')
    expect(items[0].text()).toContain('2026年4月10日')
    expect((wrapper.find('[data-testid="reading-started"]').element as HTMLInputElement).value).toBe('')
    expect((wrapper.find('[data-testid="reading-finished"]').element as HTMLInputElement).value).toBe('')
    expect(items[0].text()).not.toContain('読書中')
    await recordReading(wrapper, '2026-05-01', '')
    items = wrapper.findAll('[data-testid="reading-item"]')
    expect(items.length).toBe(2)
    expect(items[1].text()).toContain('読書中')
  })

  it('AC-0003-10 日付の入力は date', async () => {
    const { wrapper } = await openBook()
    expect(wrapper.find('[data-testid="reading-started"]').attributes('type')).toBe('date')
    expect(wrapper.find('[data-testid="reading-finished"]').attributes('type')).toBe('date')
  })

  it('AC-0003-11 学んだことは、その reading-item の中にだけ増える', async () => {
    const { wrapper } = await openBook()
    await recordReading(wrapper, '2026-04-01', '2026-04-10')
    await recordReading(wrapper, '2026-05-01', '')
    const first = () => wrapper.findAll('[data-testid="reading-item"]')[0]
    const second = () => wrapper.findAll('[data-testid="reading-item"]')[1]
    await first().find('[data-testid="note-text"]').setValue('余白の使い方が面白い')
    await first().find('[data-testid="note-submit"]').trigger('click')
    await flushPromises()
    expect(first().findAll('[data-testid="note-item"]').length).toBe(1)
    expect(first().find('[data-testid="note-item"]').text()).toContain('余白の使い方が面白い')
    expect(second().findAll('[data-testid="note-item"]').length).toBe(0)
    expect((first().find('[data-testid="note-text"]').element as HTMLInputElement).value).toBe('')
    await second().find('[data-testid="note-text"]').setValue('読書中の気づき')
    await second().find('[data-testid="note-submit"]').trigger('click')
    await flushPromises()
    expect(second().findAll('[data-testid="note-item"]').length).toBe(1)
  })

  it('AC-0003-12 読み終えた日が読み始めた日より前なら error-message が出て、記録は増えない', async () => {
    const { wrapper } = await openBook()
    await recordReading(wrapper, '2026-04-10', '2026-04-09')
    expect(wrapper.find('[data-testid="error-message"]').text()).toContain('読み終えた日')
    expect(wrapper.findAll('[data-testid="reading-item"]').length).toBe(0)
  })

  it('AC-0003-13 買った記録と読んだ記録が同じ画面の区画に分かれ、各区画は API が返した順に並ぶ。学んだことは書いた順に並ぶ', async () => {
    const { wrapper } = await openBook({
      purchases: [
        { id: 2, book_id: 1, date: '2025-12-31', place: '先の店', price: 100 },
        { id: 1, book_id: 1, date: '2026-03-05', place: '後の店', price: 1500 },
      ],
      readings: [
        { id: 7, book_id: 1, started: '2026-01-10', finished: null, notes: [] },
        { id: 8, book_id: 1, started: '2026-06-01', finished: null, notes: [] },
      ],
    })
    const headings = wrapper.findAll('h2').map((h) => h.text())
    expect(headings.indexOf('買った記録')).toBeGreaterThanOrEqual(0)
    expect(headings.indexOf('買った記録')).toBeLessThan(headings.indexOf('読んだ記録'))
    const purchases = wrapper.findAll('[data-testid="purchase-item"]')
    expect(purchases[0].text()).toContain('先の店')
    expect(purchases[1].text()).toContain('後の店')
    const items = wrapper.findAll('[data-testid="reading-item"]')
    expect(items[0].text()).toContain('2026年1月10日')
    expect(items[1].text()).toContain('2026年6月1日')
    for (const text of ['一つ目', '二つ目']) {
      const first = wrapper.findAll('[data-testid="reading-item"]')[0]
      await first.find('[data-testid="note-text"]').setValue(text)
      await first.find('[data-testid="note-submit"]').trigger('click')
      await flushPromises()
    }
    const notes = wrapper.findAll('[data-testid="reading-item"]')[0].findAll('[data-testid="note-item"]')
    expect(notes.map((n) => n.text())).toEqual(['一つ目', '二つ目'])
  })

  it('detail 読んだ記録が無いとき「読んだ記録はまだありません」、学んだことが無いとき「学んだことはまだありません」と出る', async () => {
    const { wrapper } = await openBook()
    expect(wrapper.text()).toContain('読んだ記録はまだありません')
    await recordReading(wrapper, '2026-04-01', '')
    expect(wrapper.find('[data-testid="reading-item"]').text()).toContain('学んだことはまだありません')
  })
})

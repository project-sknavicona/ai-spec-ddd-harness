// FEAT-0002 買った記録（画面の受入基準）
import { describe, it, expect, afterEach, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import App from './App.vue'
import { routes } from './router'
import { installFakeBackend } from './fakeBackend'

async function openBook() {
  const backend = installFakeBackend([{ id: 1, title: '本', author: '著者', isbn: null, purchases: [], readings: [] }])
  const router = createRouter({ history: createMemoryHistory(), routes })
  router.push('/books/1')
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return { wrapper, backend }
}

async function record(wrapper: Awaited<ReturnType<typeof openBook>>['wrapper'], date: string, place: string, price: string) {
  await wrapper.find('[data-testid="purchase-date"]').setValue(date)
  await wrapper.find('[data-testid="purchase-place"]').setValue(place)
  await wrapper.find('[data-testid="purchase-price"]').setValue(price)
  await wrapper.find('[data-testid="purchase-submit"]').trigger('click')
  await flushPromises()
}

afterEach(() => vi.restoreAllMocks())

describe('FEAT-0002', () => {
  it('AC-0002-07 買った記録が増え、価格が「1,500 円」「0 円」「1,234,567 円」の書き方で出る', async () => {
    const { wrapper } = await openBook()
    await record(wrapper, '2026-03-05', '駅前の書店', '1500')
    let items = wrapper.findAll('[data-testid="purchase-item"]')
    expect(items.length).toBe(1)
    expect(items[0].text()).toContain('1,500 円')
    expect(items[0].text()).toContain('駅前の書店')
    expect(items[0].text()).toContain('2026年3月5日')
    expect((wrapper.find('[data-testid="purchase-place"]').element as HTMLInputElement).value).toBe('')
    expect((wrapper.find('[data-testid="purchase-price"]').element as HTMLInputElement).value).toBe('')
    await record(wrapper, '2026-03-06', '古本屋', '0')
    await record(wrapper, '2026-03-07', '通販', '1234567')
    items = wrapper.findAll('[data-testid="purchase-item"]')
    expect(items.length).toBe(3)
    expect(items[1].find('strong').text()).toBe('0 円')
    expect(items[2].find('strong').text()).toBe('1,234,567 円')
    expect(items[0].find('strong').text()).toBe('1,500 円')
  })

  it('AC-0002-06 画面は API が返した順（日付の古い順）のまま並べる', async () => {
    const rec = (id: number, date: string, place: string) => ({ id, book_id: 1, date, place, price: 100 })
    const backend = installFakeBackend([{ id: 1, title: '本', author: '著者', isbn: null, readings: [],
      purchases: [rec(2, '2025-12-31', '一番目'), rec(1, '2026-05-01', '二番目')] }])
    expect(backend.books.length).toBe(1)
    const router = createRouter({ history: createMemoryHistory(), routes })
    router.push('/books/1')
    await router.isReady()
    const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
    await flushPromises()
    const items = wrapper.findAll('[data-testid="purchase-item"]')
    expect(items[0].text()).toContain('一番目')
    expect(items[1].text()).toContain('二番目')
  })

  it('AC-0002-08 価格が負の数なら error-message が出て、記録は増えない', async () => {
    const { wrapper } = await openBook()
    await record(wrapper, '2026-03-05', '書店', '-1')
    const message = wrapper.find('[data-testid="error-message"]').text()
    expect(message).toBe('価格は 0 円以上の整数で入れてください（小数や文字は使えません）')
    expect(wrapper.findAll('[data-testid="purchase-item"]').length).toBe(0)
  })

  it('AC-0002-07 画面の約束：日付の入力は date、価格の入力は number', async () => {
    const { wrapper } = await openBook()
    expect(wrapper.find('[data-testid="purchase-date"]').attributes('type')).toBe('date')
    expect(wrapper.find('[data-testid="purchase-price"]').attributes('type')).toBe('number')
  })

  it('detail 買った記録が無いとき「買った記録はまだありません」と出る', async () => {
    const { wrapper } = await openBook()
    expect(wrapper.text()).toContain('買った記録はまだありません')
  })
})

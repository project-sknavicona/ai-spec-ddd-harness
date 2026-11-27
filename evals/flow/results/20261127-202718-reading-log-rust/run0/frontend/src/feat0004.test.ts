// FEAT-0004 年ごとの集計（画面の受入基準）
import { describe, it, expect, afterEach, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import App from './App.vue'
import { routes } from './router'
import { installFakeBackend, type FakeStats } from './fakeBackend'

async function openStats(stats: Record<number, FakeStats> = {}) {
  const backend = installFakeBackend([], stats)
  const router = createRouter({ history: createMemoryHistory(), routes })
  router.push('/stats')
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return { wrapper, backend }
}

type W = Awaited<ReturnType<typeof openStats>>['wrapper']

async function show(wrapper: W, year: string) {
  await wrapper.find('[data-testid="stats-year"]').setValue(year)
  await wrapper.find('[data-testid="stats-submit"]').trigger('click')
  await flushPromises()
}

afterEach(() => vi.restoreAllMocks())

describe('FEAT-0004', () => {
  it('AC-0004-06 年を入れて集計を出すと、その年の数が出る', async () => {
    const { wrapper, backend } = await openStats({ 2026: { books_finished: 2, readings_finished: 3, spent: 2300 } })
    await show(wrapper, '2026')
    expect(wrapper.find('[data-testid="stats-books-finished"]').text()).toBe('2 冊')
    expect(wrapper.find('[data-testid="stats-readings-finished"]').text()).toBe('3 回')
    expect(wrapper.find('[data-testid="stats-spent"]').text()).toBe('2,300 円')
    expect(backend.calls).toContain('GET /api/stats/yearly?year=2026')
  })

  it('AC-0004-04 記録の無い年は、すべて 0 で出る', async () => {
    const { wrapper } = await openStats()
    await show(wrapper, '2026')
    expect(wrapper.find('[data-testid="stats-books-finished"]').text()).toBe('0 冊')
    expect(wrapper.find('[data-testid="stats-readings-finished"]').text()).toBe('0 回')
    expect(wrapper.find('[data-testid="stats-spent"]').text()).toBe('0 円')
  })

  it('AC-0004-06 nav-stats を押して集計の画面へ移り、集計を出せる', async () => {
    installFakeBackend([], { 2026: { books_finished: 1, readings_finished: 1, spent: 100 } })
    const router = createRouter({ history: createMemoryHistory(), routes })
    router.push('/')
    await router.isReady()
    const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
    await flushPromises()
    await wrapper.find('[data-testid="nav-stats"]').trigger('click')
    await flushPromises()
    await show(wrapper, '2026')
    expect(wrapper.find('[data-testid="stats-spent"]').text()).toBe('100 円')
  })

  it('AC-0004-07 使ったお金は「1,500 円」「0 円」「1,234,567 円」の書き方で出る', async () => {
    const { wrapper } = await openStats({
      2024: { books_finished: 0, readings_finished: 0, spent: 1500 },
      2025: { books_finished: 0, readings_finished: 0, spent: 0 },
      2026: { books_finished: 0, readings_finished: 0, spent: 1234567 },
    })
    const spent = () => wrapper.find('[data-testid="stats-spent"]').text()
    await show(wrapper, '2024')
    expect(spent()).toContain('1,500 円')
    await show(wrapper, '2025')
    expect(spent()).toContain('0 円')
    expect(spent()).not.toContain('1,500')
    await show(wrapper, '2026')
    expect(spent()).toContain('1,234,567 円')
  })

  it('AC-0004-08 年が空なら error-message に、年を入れる必要があることが出る', async () => {
    const { wrapper } = await openStats()
    await show(wrapper, '')
    expect(wrapper.find('[data-testid="error-message"]').text()).toBe('年を入れてください')
  })

  it('AC-0004-08 範囲外の年は、API の断りの文が error-message に出て、前の集計は消える', async () => {
    const { wrapper } = await openStats({ 2026: { books_finished: 1, readings_finished: 1, spent: 1 } })
    await show(wrapper, '2026')
    expect(wrapper.find('[data-testid="stats-spent"]').exists()).toBe(true)
    await show(wrapper, '10000')
    expect(wrapper.find('[data-testid="error-message"]').text()).toBe('年は 1 から 9999 の整数で入れてください')
    expect(wrapper.find('[data-testid="stats-spent"]').exists()).toBe(false)
  })

  it('detail 年の入力は number で、開いたとき今年が入っている。集計は押したときに出る', async () => {
    const { wrapper, backend } = await openStats()
    const input = wrapper.find('[data-testid="stats-year"]')
    expect(input.attributes('type')).toBe('number')
    expect((input.element as HTMLInputElement).value).toBe(String(new Date().getFullYear()))
    expect(wrapper.find('[data-testid="stats-spent"]').exists()).toBe(false)
    expect(backend.calls.length).toBe(0)
  })
})

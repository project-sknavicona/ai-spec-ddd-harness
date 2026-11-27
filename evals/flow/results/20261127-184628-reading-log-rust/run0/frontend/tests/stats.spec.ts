import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { click, mockApi, mountApp, tid, type } from './helpers'
import { fakeServer } from './fake'

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date('2026-06-15T12:00:00'))
})
afterEach(() => {
  vi.useRealTimers()
  document.body.innerHTML = ''
})

const stats = (year: number, extra = 0) => ({
  status: 200,
  body: { year, books_finished: 2 + extra, readings_finished: 3 + extra, spent: 3400 + extra },
})
const statsApi = () =>
  mockApi((m, p) => {
    const mm = p.match(/^\/api\/stats\/yearly\?year=(\d+)$/)
    return mm ? stats(Number(mm[1]), mm[1] === '2025' ? 1 : 0) : undefined
  })

describe('AC-0005-17 集計の画面を開く', () => {
  it('今年の集計を自動で出す', async () => {
    const calls = statsApi()
    const { wrapper } = await mountApp('/')
    await click(wrapper, 'nav-stats')
    expect((tid(wrapper, 'stats-year').element as HTMLInputElement).value).toBe('2026')
    expect(calls.some((c) => c.path === '/api/stats/yearly?year=2026')).toBe(true)
    expect(tid(wrapper, 'stats-books-finished').text()).toBe('2')
    expect(tid(wrapper, 'stats-readings-finished').text()).toBe('3')
    expect(tid(wrapper, 'stats-spent').text()).toBe('3400')
  })
})

describe('AC-0005-18 年を変えて集計を出す', () => {
  it('その年で API を呼び、値を出し直す', async () => {
    const calls = statsApi()
    const { wrapper } = await mountApp('/stats')
    await type(wrapper, 'stats-year', 2025)
    await click(wrapper, 'stats-submit')
    expect(calls.some((c) => c.path === '/api/stats/yearly?year=2025')).toBe(true)
    expect(tid(wrapper, 'stats-spent').text()).toBe('3401')
  })
})

describe('AC-0005-19 年が 4 桁でない', () => {
  it('API を呼ばず error-message を出す', async () => {
    const calls = statsApi()
    const { wrapper } = await mountApp('/stats')
    const before = calls.length
    await type(wrapper, 'stats-year', 26)
    await click(wrapper, 'stats-submit')
    expect(calls.length).toBe(before)
    expect(tid(wrapper, 'error-message').exists()).toBe(true)
  })
})

describe('AC-0005-22 ナビ', () => {
  it('本の画面と集計の画面にもあり、押すと移る', async () => {
    const server = fakeServer()
    mockApi((m, p, b) => server(m, p, b) ?? (p.startsWith('/api/stats') ? stats(2026) : undefined))
    const { wrapper, router } = await mountApp('/books/1')
    expect(tid(wrapper, 'nav-books').exists()).toBe(true)
    expect(tid(wrapper, 'nav-stats').exists()).toBe(true)
    await click(wrapper, 'nav-stats')
    expect(router.currentRoute.value.path).toBe('/stats')
    expect(tid(wrapper, 'nav-books').exists()).toBe(true)
    expect(tid(wrapper, 'nav-stats').exists()).toBe(true)
    await click(wrapper, 'nav-books')
    expect(router.currentRoute.value.path).toBe('/')
    await flushPromises()
  })
})

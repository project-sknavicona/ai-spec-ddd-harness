import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { clearError } from './error'
import { hasJapanese } from './api'
import { currentYearJst } from './stats'
import { installFakeApi, type FakeServer } from './testing/fakeApi'
import { openScreen, type Screen } from './testing/helpers'

let server: FakeServer
let screen: Screen

function seed() {
  server.books.push({ id: 1, title: 'A', author: 'x', isbn: null }, { id: 2, title: 'B', author: 'x', isbn: null })
  server.readings.push(
    { id: 1, book_id: 1, started: '2025-01-01', finished: '2025-01-10' },
    { id: 2, book_id: 2, started: '2025-02-01', finished: '2025-02-10' },
  )
  server.purchases.push({ id: 3, book_id: 1, date: '2025-03-01', place: null, price: 1500 })
}

async function show(year: string) {
  await screen.byId('stats-year').setValue(year)
  await screen.byId('stats-submit').trigger('submit')
  await flushPromises()
}

beforeEach(() => {
  clearError()
  server = installFakeApi()
  // 時計だけを固定する（日本時間の 2026-11-27）
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date('2026-11-27T03:00:00+09:00'))
})

afterEach(() => {
  screen?.wrapper.unmount()
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe('FEAT-0003 年ごとの集計の画面', () => {
  it('AC-0003-03: 誤った年は、日本語の誤りを error-message に出す', async () => {
    screen = await openScreen('/stats')
    // 「year が 2 つ」は画面からは作れないので、Rust のテスト（AC-0003-03）が確かめる
    for (const year of ['', 'abc', '20', '999', '0999', '10000', '2026.5', '-2026']) {
      clearError()
      await show(year)
      expect(screen.byId('error-message').exists(), year).toBe(true)
      expect(hasJapanese(screen.byId('error-message').text())).toBe(true)
    }
    await show('1000')
    expect(screen.byId('error-message').exists()).toBe(false)
    await show('9999')
    expect(screen.byId('error-message').exists()).toBe(false)
  })

  it('誤った年のあとは、前の集計を消す', async () => {
    seed()
    screen = await openScreen('/stats')
    await show('2025')
    expect(screen.byId('stats-spent').text()).toBe('1,500 円')
    await show('20')
    expect(screen.byId('error-message').exists()).toBe(true)
    expect(screen.byId('stats-spent').exists()).toBe(false)
  })

  it('AC-0003-04: 最初は日本時間の今年を出し、記録の無い年は 0 と案内、お金は「1,500 円」', async () => {
    seed()
    screen = await openScreen('/stats')
    expect((screen.byId('stats-year').element as HTMLInputElement).value).toBe('2026')
    expect(screen.byId('stats-books-finished').text()).toBe('0')
    expect(screen.byId('stats-readings-finished').text()).toBe('0')
    expect(screen.byId('stats-spent').text()).toBe('0 円')
    expect(screen.byId('stats-empty').text()).toContain('この年の記録はありません')
    await show('2099')
    expect(screen.byId('stats-empty').text()).toContain('この年の記録はありません')
    expect(screen.byId('stats-books-finished').text()).toBe('0')
    expect(screen.byId('stats-readings-finished').text()).toBe('0')
    expect(screen.byId('stats-spent').text()).toBe('0 円')
    await show('2025')
    expect(screen.byId('stats-empty').exists()).toBe(false)
    expect(screen.byId('stats-spent').text()).toBe('1,500 円')
    expect(screen.byId('stats-books-finished').text()).toBe('2')
    expect(screen.byId('stats-readings-finished').text()).toBe('2')
  })

  it('AC-0003-04: 年の切り替わりは、日本時間で決める', () => {
    expect(currentYearJst(new Date('2026-12-31T14:59:59Z'))).toBe(2026)
    expect(currentYearJst(new Date('2026-12-31T15:00:00Z'))).toBe(2027)
    expect(currentYearJst(new Date('2026-11-26T15:30:00Z'))).toBe(2026)
  })

  it('AC-0003-04: 日本時間が年をまたぐ瞬間の画面は、新しい年を出す', async () => {
    vi.setSystemTime(new Date('2026-12-31T15:00:00Z'))
    screen = await openScreen('/stats')
    expect((screen.byId('stats-year').element as HTMLInputElement).value).toBe('2027')
  })

  it('AC-0003-04: 協定世界時 2026-11-26 15:30（日本時間 2026-11-27 0:30）でも、画面は 2026 を出す', async () => {
    vi.setSystemTime(new Date('2026-11-26T15:30:00Z'))
    screen = await openScreen('/stats')
    expect((screen.byId('stats-year').element as HTMLInputElement).value).toBe('2026')
  })

  it('nav-stats から集計へ移れる', async () => {
    screen = await openScreen('/')
    await screen.byId('nav-stats').trigger('click')
    await flushPromises()
    expect(screen.byId('stats-submit').exists()).toBe(true)
  })
})

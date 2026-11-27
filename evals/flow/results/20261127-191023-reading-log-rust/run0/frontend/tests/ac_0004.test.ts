// FEAT-0004 年ごとの集計（画面の受入基準）
import { afterEach, describe, expect, it, vi } from 'vitest'
import { fakeApi, flushPromises, open, tid } from './helpers'

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})

const STATS = (year: number) => ({ year, books_finished: 2, readings_finished: 3, spent: year === 2026 ? 2300 : year })

describe('AC-0004-08 年を入力して集計を出す', () => {
  it('使ったお金・読み終えた本の数・読み終えた回数を書き表す', async () => {
    const calls = fakeApi((c) => {
      const m = c.path.match(/^\/api\/stats\/yearly\?year=(\d+)$/)
      if (m) return { status: 200, body: STATS(Number(m[1])) }
    })
    const { wrapper } = await open('/stats')
    expect(wrapper.find(tid('stats-year')).attributes('type')).toBe('number')
    await wrapper.find(tid('stats-year')).setValue('2026')
    await wrapper.find(tid('stats-submit')).trigger('click')
    await flushPromises()
    expect(calls[calls.length - 1].path).toBe('/api/stats/yearly?year=2026')
    expect(wrapper.find(tid('stats-spent')).text()).toContain('2,300 円')
    expect(wrapper.find(tid('stats-books-finished')).text()).toContain('2 冊')
    expect(wrapper.find(tid('stats-readings-finished')).text()).toContain('3 回')
  })
  it('0 件のときも 0 を書き表す', async () => {
    fakeApi(() => ({ status: 200, body: { year: 2026, books_finished: 0, readings_finished: 0, spent: 0 } }))
    const { wrapper } = await open('/stats')
    expect(wrapper.find(tid('stats-spent')).text()).toContain('0 円')
    expect(wrapper.find(tid('stats-books-finished')).text()).toContain('0 冊')
    expect(wrapper.find(tid('stats-readings-finished')).text()).toContain('0 回')
  })
})

describe('AC-0004-09 画面を開いたとき・年の誤り', () => {
  it('stats-year に今年（日本時間）が入り、その年の集計がすぐ出る', async () => {
    // UTC 2026-12-31 16:00 は日本時間で 2027-01-01 01:00
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(new Date('2026-12-31T16:00:00Z'))
    const calls = fakeApi((c) => {
      const m = c.path.match(/^\/api\/stats\/yearly\?year=(\d+)$/)
      if (m) return { status: 200, body: STATS(Number(m[1])) }
    })
    const { wrapper } = await open('/stats')
    expect((wrapper.find(tid('stats-year')).element as HTMLInputElement).value).toBe('2027')
    expect(calls.map((c) => c.path)).toContain('/api/stats/yearly?year=2027')
    expect(wrapper.find(tid('stats-spent')).text()).toContain('2,027 円')
  })
  it('API が年を断ったとき、その理由をそのまま出し、集計は更新されない', async () => {
    const msg = '年は 1000 から 9999 の整数で入力してください'
    const calls = fakeApi((c) => {
      const m = c.path.match(/^\/api\/stats\/yearly\?year=(\d+)$/)
      if (m && Number(m[1]) >= 1000 && Number(m[1]) <= 9999) return { status: 200, body: STATS(Number(m[1])) }
      return { status: 400, body: { error: msg } }
    })
    const { wrapper } = await open('/stats')
    await wrapper.find(tid('stats-year')).setValue('2026')
    await wrapper.find(tid('stats-submit')).trigger('click')
    await flushPromises()
    const before = wrapper.find(tid('stats-spent')).text()
    expect(before).toContain('2,300 円')
    for (const [value, path] of [
      ['0', '/api/stats/yearly?year=0'],
      ['999', '/api/stats/yearly?year=999'],
      ['10000', '/api/stats/yearly?year=10000'],
      ['', '/api/stats/yearly'],
    ]) {
      await wrapper.find(tid('stats-year')).setValue(value)
      await wrapper.find(tid('stats-submit')).trigger('click')
      await flushPromises()
      expect(calls[calls.length - 1].path).toBe(path)
      expect(wrapper.find(tid('error-message')).text()).toBe(msg)
      expect(wrapper.find(tid('stats-spent')).text()).toBe(before)
    }
  })
  it('次に成功すると、error-message は消える', async () => {
    fakeApi((c) =>
      c.path.endsWith('year=0')
        ? { status: 400, body: { error: '年は 1000 から 9999 の整数で入力してください' } }
        : { status: 200, body: STATS(2026) },
    )
    const { wrapper } = await open('/stats')
    await wrapper.find(tid('stats-year')).setValue('0')
    await wrapper.find(tid('stats-submit')).trigger('click')
    await flushPromises()
    expect(wrapper.find(tid('error-message')).exists()).toBe(true)
    await wrapper.find(tid('stats-year')).setValue('2026')
    await wrapper.find(tid('stats-submit')).trigger('click')
    await flushPromises()
    expect(wrapper.find(tid('error-message')).exists()).toBe(false)
  })
})

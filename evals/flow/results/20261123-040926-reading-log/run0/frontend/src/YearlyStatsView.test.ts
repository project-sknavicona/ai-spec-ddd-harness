import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import YearlyStatsView from './YearlyStatsView.vue'
import * as api from './api'
import { ApiError } from './errors'

vi.mock('./api')

const stats = (year: number): api.YearlyStats => ({ year, books_finished: 2, readings_finished: 3, spent: 1500 })

// form の submit は、document に付いていないと jsdom で起きないので、付けて、終わったら外す。
afterEach(() => {
  document.body.innerHTML = ''
})

beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(api.yearlyStats).mockImplementation(async (y) => stats(y))
})

describe('年ごとの集計の画面', () => {
  it('AC-0005-06: 画面を開いたとき、年の欄は今年で、今年の集計を表示する', async () => {
    const thisYear = new Date().getFullYear()
    const w = mount(YearlyStatsView, { attachTo: document.body })
    await flushPromises()
    expect((w.get('[data-testid="year"]').element as HTMLInputElement).value).toBe(String(thisYear))
    expect(api.yearlyStats).toHaveBeenCalledWith(thisYear)
  })

  it('AC-0005-06: 年の欄に 2026 を入れると、読み終えた本・読み終えた回数・使った金額を表示する', async () => {
    const w = mount(YearlyStatsView, { attachTo: document.body })
    await flushPromises()
    // 今年が 2026 でも空振りしないよう、いったん別の年にしてから入れる
    await w.get('[data-testid="year"]').setValue('1999')
    await flushPromises()
    vi.mocked(api.yearlyStats).mockClear()
    await w.get('[data-testid="year"]').setValue('2026')
    await flushPromises()
    expect(api.yearlyStats).toHaveBeenCalledTimes(1)
    expect(api.yearlyStats).toHaveBeenLastCalledWith(2026)
    expect(w.text()).toContain('読み終えた本 2 冊')
    expect(w.text()).toContain('読み終えた回数 3 回')
    expect(w.text()).toContain('使った金額 1,500円')
  })

  it('AC-0005-06: 年の欄に「26」を入れると、API を呼ばず、「年を 4 桁で入れてください」と表示する', async () => {
    const w = mount(YearlyStatsView, { attachTo: document.body })
    await flushPromises()
    vi.mocked(api.yearlyStats).mockClear()
    await w.get('[data-testid="year"]').setValue('26')
    await flushPromises()
    expect(api.yearlyStats).not.toHaveBeenCalled()
    expect(w.text()).toContain('年を 4 桁で入れてください')
  })

  it('AC-0005-07: API が 500 を返すと、「通信に失敗しました。もう一度お試しください」と表示し、直前の集計を残す', async () => {
    const w = mount(YearlyStatsView, { attachTo: document.body })
    await flushPromises()
    await w.get('[data-testid="year"]').setValue('1999')
    await flushPromises()
    vi.mocked(api.yearlyStats).mockRejectedValue(new ApiError(500))
    await w.get('[data-testid="year"]').setValue('2025')
    await flushPromises()
    expect(w.text()).toContain('通信に失敗しました。もう一度お試しください')
    expect(w.text()).toContain('使った金額 1,500円')
  })

  it('AC-0005-06: 1000 より小さい 4 桁の年で API が 400 を返すと、「入力を確かめてください」と表示する', async () => {
    const w = mount(YearlyStatsView, { attachTo: document.body })
    await flushPromises()
    vi.mocked(api.yearlyStats).mockRejectedValue(new ApiError(400))
    await w.get('[data-testid="year"]').setValue('0999')
    await flushPromises()
    expect(w.text()).toContain('入力を確かめてください')
  })

  it('AC-0005-06: 遅れて返った前の年の集計で、「年を 4 桁で入れてください」の文言を消さない', async () => {
    let release: (v: api.YearlyStats) => void = () => {}
    vi.mocked(api.yearlyStats).mockImplementation(() => new Promise((r) => (release = r)))
    const w = mount(YearlyStatsView, { attachTo: document.body })
    await w.get('[data-testid="year"]').setValue('2020')
    await w.get('[data-testid="year"]').setValue('20')
    release(stats(2020))
    await flushPromises()
    expect(w.text()).toContain('年を 4 桁で入れてください')
  })
})

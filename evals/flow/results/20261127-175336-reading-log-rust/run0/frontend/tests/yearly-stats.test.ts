// FEAT-0005 年ごとの集計の画面
import { describe, it, expect, afterEach } from 'vitest'
import { mount, enableAutoUnmount } from '@vue/test-utils'
import YearlyStats from '../src/components/YearlyStats.vue'
import { fakeApi, failure, flushPromises } from './helpers'

enableAutoUnmount(afterEach)

describe('集計の画面', () => {
  it('AC-0005-06 年を入れると、API から集計を取って表示する', async () => {
    const asked: string[] = []
    const api = fakeApi({
      yearly: async (year) => {
        asked.push(year)
        return { year: 2026, books_finished: 2, readings_finished: 3, spent: 1500 }
      },
    })
    const w = mount(YearlyStats, { attachTo: document.body, props: { api } })
    await w.find('[data-testid="year"]').setValue('2026')
    await w.find('form').trigger('submit')
    await flushPromises()
    expect(asked).toEqual(['2026'])
    const text = w.text()
    expect(text).toContain('読み終えた本 2 冊')
    expect(text).toContain('読み終えた記録 3 件')
    expect(text).toContain('使った金額 1,500 円')
  })

  it('AC-0005-09 集計が拒否されたら「集計を取得できませんでした」と表示し、数字は更新されない', async () => {
    let n = 0
    const asked: string[] = []
    const api = fakeApi({
      yearly: async (year) => {
        asked.push(year)
        n += 1
        if (n === 1) return { year: 2026, books_finished: 2, readings_finished: 3, spent: 1500 }
        throw failure(400)
      },
    })
    const w = mount(YearlyStats, { attachTo: document.body, props: { api } })
    await w.find('[data-testid="year"]').setValue('2026')
    await w.find('form').trigger('submit')
    await flushPromises()
    await w.find('[data-testid="year"]').setValue('99')
    await w.find('[data-testid="load"]').trigger('click')
    await flushPromises()
    expect(asked).toEqual(['2026', '99'])
    expect(w.text()).toContain('集計を取得できませんでした')
    expect(w.text()).not.toContain('エラー')
    expect(w.text()).toContain('使った金額 1,500 円')
  })
})

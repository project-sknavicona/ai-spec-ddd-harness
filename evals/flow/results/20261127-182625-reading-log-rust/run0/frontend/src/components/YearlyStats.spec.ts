import { describe, it, expect, vi, afterEach } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import YearlyStats from './YearlyStats.vue'

afterEach(() => vi.unstubAllGlobals())

describe('AC-0004-06 年ごとの集計を画面で見る', () => {
  it('年を選ぶと GET /api/stats/yearly?year=2026 を呼び、見出しと応答の値を表示する', async () => {
    const urls: string[] = []
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string) => {
        urls.push(url)
        return new Response(JSON.stringify({ year: 2026, books_finished: 4, readings_finished: 5, spent: 12345 }), {
          status: 200,
        })
      }),
    )
    const w = mount(YearlyStats)
    await flushPromises()
    await w.find('input[name="year"]').setValue('2026')
    await w.find('form').trigger('submit')
    await flushPromises()

    expect(urls).toContain('/api/stats/yearly?year=2026')
    const rows = w.findAll('tr').map((tr) => [tr.find('th').text(), tr.find('td').text()])
    expect(rows).toEqual([
      ['支出額', '12345円'],
      ['読了記録数', '5'],
      ['読了冊数', '4'],
    ])
  })

  it('年が正しくないときは送らず、メッセージを表示する', async () => {
    const fetchMock = vi.fn(async () => new Response('{}', { status: 200 }))
    vi.stubGlobal('fetch', fetchMock)
    const w = mount(YearlyStats)
    await w.find('input[name="year"]').setValue('abc')
    await w.find('form').trigger('submit')
    await flushPromises()
    expect(fetchMock).not.toHaveBeenCalled()
    expect(w.text()).toContain('年は 1〜9999 の整数で入力してください')
  })
})

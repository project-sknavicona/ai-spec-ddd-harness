import { afterEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { installFetch } from '../testing/fetch'
import { mountAt } from '../testing/mount'

afterEach(() => vi.unstubAllGlobals())

async function enterYear(wrapper: Awaited<ReturnType<typeof mountAt>>['wrapper'], year: string) {
  await wrapper.find('input[name="year"]').setValue(year)
  await flushPromises()
}

describe('年ごとの集計画面', () => {
  it('AC-0005-14 年を入れると、その年の集計を日本語の形で表示する', async () => {
    const calls = installFetch(() => ({
      status: 200,
      json: { year: 2026, books_finished: 3, readings_finished: 4, spent: 5200 },
    }))
    const { wrapper } = await mountAt('/stats')
    await enterYear(wrapper, '2026')
    expect(calls).toHaveLength(1)
    expect(calls[0].url).toBe('/api/stats/yearly?year=2026')
    const text = wrapper.find('[data-testid="stats-result"]').text()
    expect(text).toContain('読み終えた本 3 冊')
    expect(text).toContain('読み終えた回数 4 回')
    expect(text).toContain('買った金額 5,200 円')
  })

  it('AC-0005-15 年を変えると、その年の集計を求め直す', async () => {
    const calls = installFetch((c) => {
      const year = Number(new URL(c.url, 'http://x').searchParams.get('year'))
      return { status: 200, json: { year, books_finished: year === 2025 ? 1 : 3, readings_finished: 2, spent: 100 } }
    })
    const { wrapper } = await mountAt('/stats')
    await enterYear(wrapper, '2026')
    await enterYear(wrapper, '2025')
    expect(calls.map((c) => c.url)).toEqual(['/api/stats/yearly?year=2026', '/api/stats/yearly?year=2025'])
    expect(wrapper.find('[data-testid="stats-result"]').text()).toContain('読み終えた本 1 冊')
  })

  it('AC-0005-16 開いた直後は、年が空で、API を呼ばず、「年を入れてください」と示す', async () => {
    const calls = installFetch(() => ({ status: 200, json: {} }))
    const { wrapper } = await mountAt('/stats')
    expect((wrapper.find('input[name="year"]').element as HTMLInputElement).value).toBe('')
    expect(calls).toHaveLength(0)
    expect(wrapper.text()).toContain('年を入れてください')
  })

  it('AC-0005-16 年を空にして表示を押しても、API を呼ばない', async () => {
    const calls = installFetch(() => ({ status: 200, json: {} }))
    const { wrapper } = await mountAt('/stats')
    await wrapper.find('[data-testid="stats-form"]').trigger('submit')
    await flushPromises()
    expect(calls).toHaveLength(0)
    expect(wrapper.text()).toContain('年を入れてください')
  })

  it('AC-0005-25 集計の API が 400 なら、年の入れ方を日本語で示す', async () => {
    installFetch(() => ({ status: 400, json: { error: 'invalid_input' } }))
    const { wrapper } = await mountAt('/stats')
    await enterYear(wrapper, 'abc')
    expect(wrapper.find('[role="alert"]').text()).toContain('年を 4 桁の数字で入れてください')
    expect(wrapper.find('[data-testid="stats-result"]').exists()).toBe(false)
  })

  it('AC-0005-26 通信に失敗したら、日本語で示す', async () => {
    installFetch(() => 'network')
    const { wrapper } = await mountAt('/stats')
    await enterYear(wrapper, '2026')
    expect(wrapper.find('[role="alert"]').text()).toContain('通信に失敗しました。もう一度お試しください')
  })

  it('AC-0005-14 表示ボタンでも、値があれば集計を求める（change を通さない経路）', async () => {
    const calls = installFetch(() => ({
      status: 200,
      json: { year: 2026, books_finished: 1, readings_finished: 1, spent: 1000 },
    }))
    const { wrapper } = await mountAt('/stats')
    const input = wrapper.find('input[name="year"]')
    ;(input.element as HTMLInputElement).value = '2026'
    await input.trigger('input')
    await wrapper.find('[data-testid="stats-form"]').trigger('submit')
    await flushPromises()
    expect(calls).toHaveLength(1)
    expect(wrapper.find('[data-testid="stats-result"]').text()).toContain('買った金額 1,000 円')
  })

  it('年を入れて change と送信が続けて起きても、同じ年を二重に求めない', async () => {
    const calls = installFetch(() => ({
      status: 200,
      json: { year: 2026, books_finished: 0, readings_finished: 0, spent: 0 },
    }))
    const { wrapper } = await mountAt('/stats')
    const input = wrapper.find('input[name="year"]')
    ;(input.element as HTMLInputElement).value = '2026'
    await input.trigger('input')
    // Enter キーで起きる順（change のあとに送信）を、待たずに続けて起こす
    void input.trigger('change')
    void wrapper.find('[data-testid="stats-form"]').trigger('submit')
    await flushPromises()
    expect(calls).toHaveLength(1)
  })

  it('AC-0005-26 集計の API が 5xx でも、日本語で示す', async () => {
    installFetch(() => ({ status: 500, json: { error: 'internal' } }))
    const { wrapper } = await mountAt('/stats')
    await enterYear(wrapper, '2026')
    expect(wrapper.find('[role="alert"]').text()).toContain('通信に失敗しました。もう一度お試しください')
  })

  it('空白だけの年は、画面では調べず、API に送る', async () => {
    const calls = installFetch(() => ({ status: 400, json: { error: 'invalid_input' } }))
    const { wrapper } = await mountAt('/stats')
    await enterYear(wrapper, ' ')
    expect(calls).toHaveLength(1)
    expect(calls[0].url).toBe('/api/stats/yearly?year=%20')
    expect(wrapper.find('[role="alert"]').text()).toContain('年を 4 桁の数字で入れてください')
  })
})

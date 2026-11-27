// FEAT-0003 年ごとの集計（画面の部分）。API の部分は backend/tests/feat0003.rs。
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { mount, flushPromises, type VueWrapper } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import App from '../src/App.vue'
import { makeRouter } from '../src/router'

type Stats = { year: number; books_finished: number; readings_finished: number; spent: number }

// 偽のバックエンド：決まった集計を返す。年が正しくなければ 400 を返す。
function fakeBackend(result: Omit<Stats, 'year'>) {
  const urls: string[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn(async (url: string) => {
      urls.push(url)
      const m = url.match(/^\/api\/stats\/yearly\?year=(.*)$/)
      if (!m || !/^[1-9][0-9]{0,3}$/.test(m[1]))
        return new Response(JSON.stringify({ error: '年は 1 から 9999 の整数で入力してください' }), { status: 400 })
      return new Response(JSON.stringify({ year: Number(m[1]), ...result }), { status: 200 })
    }),
  )
  return { urls }
}

async function open(): Promise<VueWrapper> {
  const router = makeRouter(createMemoryHistory())
  router.push('/stats')
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return wrapper
}

const t = (w: VueWrapper, id: string) => w.get(`[data-testid="${id}"]`)

beforeEach(() => {
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

describe('FEAT-0003 画面', () => {
  // AC-0003-08
  it('AC-0003-08 年の入力の初めの値は、今日の年', async () => {
    vi.useFakeTimers({ toFake: ['Date'], now: new Date(2026, 10, 27, 12, 0, 0) })
    fakeBackend({ books_finished: 0, readings_finished: 0, spent: 0 })
    const w = await open()
    const input = t(w, 'stats-year')
    expect(input.attributes('type')).toBe('number')
    expect((input.element as HTMLInputElement).value).toBe('2026')
  })

  // AC-0003-09
  it('AC-0003-09 年を入れて集計を出すと、3 つの値が出る', async () => {
    const { urls } = fakeBackend({ books_finished: 2, readings_finished: 3, spent: 2300 })
    const w = await open()
    await t(w, 'stats-year').setValue(2026)
    await t(w, 'stats-submit').trigger('click')
    await flushPromises()
    expect(urls[urls.length - 1]).toBe('/api/stats/yearly?year=2026')
    expect(t(w, 'stats-books-finished').text()).toBe('2')
    expect(t(w, 'stats-readings-finished').text()).toBe('3')
    expect(t(w, 'stats-spent').text()).toBe('2,300 円')
  })

  // AC-0003-10
  it('AC-0003-10 記録が 1 件も無いとき、0 冊・0 回・0 円が出る', async () => {
    fakeBackend({ books_finished: 0, readings_finished: 0, spent: 0 })
    const w = await open()
    await t(w, 'stats-year').setValue(2026)
    await t(w, 'stats-submit').trigger('click')
    await flushPromises()
    expect(t(w, 'stats-books-finished').text()).toBe('0')
    expect(t(w, 'stats-readings-finished').text()).toBe('0')
    expect(t(w, 'stats-spent').text()).toBe('0 円')
  })

  // AC-0003-11
  it('AC-0003-11 年を空にして集計を出すと、日本語の知らせが出る', async () => {
    fakeBackend({ books_finished: 1, readings_finished: 1, spent: 1 })
    const w = await open()
    // 先に成功させ、そのあとで空にする。前の年の結果は消える。
    await t(w, 'stats-year').setValue(2026)
    await t(w, 'stats-submit').trigger('click')
    await flushPromises()
    expect(w.find('[data-testid="stats-books-finished"]').exists()).toBe(true)
    for (const bad of ['', '0', '10000']) {
      await t(w, 'stats-year').setValue(bad)
      await t(w, 'stats-submit').trigger('click')
      await flushPromises()
      expect(t(w, 'error-message').text()).toBe('年は 1 から 9999 の整数で入力してください')
      expect(w.find('[data-testid="stats-books-finished"]').exists()).toBe(false)
    }
  })
})

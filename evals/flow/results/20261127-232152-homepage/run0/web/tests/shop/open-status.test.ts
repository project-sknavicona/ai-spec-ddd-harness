import { afterEach, describe, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import HomePage from '../../src/shop/HomePage.vue'
import ShopPage from '../../src/shop/ShopPage.vue'
import { isBusinessDay, isRegularHoliday, isYearEndHoliday, openStatus } from '../../src/shop/domain/business-calendar'
import { toJapanDateTime } from '../../src/shop/domain/japan-time'

async function open(path: string) {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: HomePage },
      { path: '/shop', component: ShopPage },
      { path: '/products', component: { template: '<div/>' } },
      { path: '/contact', component: { template: '<div/>' } },
    ],
  })
  router.push(path)
  await router.isReady()
  const comp = path.startsWith('/shop') ? ShopPage : HomePage
  const w = mount(comp, { global: { plugins: [router] } })
  await flushPromises()
  return w
}
const status = async (now: string) => (await open(`/?now=${now}`)).get('[data-testid="open-status"]').text()

afterEach(() => vi.useRealTimers())

describe('FEAT-0002 今日の営業状態（REQ-0002-01）', () => {
  it('AC-0002-01 2026-12-14T08:00（月 8:00）は「営業中」', async () => {
    expect(await status('2026-12-14T08:00')).toBe('営業中')
  })
  it('AC-0002-02 2026-12-14T17:59（月 17:59）は「営業中」', async () => {
    expect(await status('2026-12-14T17:59')).toBe('営業中')
  })
  it('AC-0002-03 2026-12-14T07:59（月 7:59）は「営業時間外」', async () => {
    expect(await status('2026-12-14T07:59')).toBe('営業時間外')
  })
  it('AC-0002-04 2026-12-14T18:00（月 18:00 ちょうどは閉店）は「営業時間外」', async () => {
    expect(await status('2026-12-14T18:00')).toBe('営業時間外')
  })
  it('AC-0002-05 2026-12-15T10:00（火曜）は「本日休業」', async () => {
    expect(await status('2026-12-15T10:00')).toBe('本日休業')
  })
  it('AC-0002-06 2026-12-15T20:00（火曜の夜も休み）は「本日休業」', async () => {
    expect(await status('2026-12-15T20:00')).toBe('本日休業')
  })
  it('AC-0002-07 2026-12-16T10:00（第 3 水曜）は「本日休業」', async () => {
    expect(await status('2026-12-16T10:00')).toBe('本日休業')
  })
  it('AC-0002-08 2026-10-21T10:00（21 日の水曜）は「本日休業」', async () => {
    expect(await status('2026-10-21T10:00')).toBe('本日休業')
  })
  it('AC-0002-09 2027-09-15T10:00（15 日の水曜）は「本日休業」', async () => {
    expect(await status('2027-09-15T10:00')).toBe('本日休業')
  })
  it('AC-0002-10 2026-10-14T10:00（14 日の水曜）は「営業中」', async () => {
    expect(await status('2026-10-14T10:00')).toBe('営業中')
  })
  it('AC-0002-11 2026-12-23T10:00（第 4 水曜）は「営業中」', async () => {
    expect(await status('2026-12-23T10:00')).toBe('営業中')
  })
  it('AC-0002-12 2026-12-30T10:00（12/30）は「営業中」', async () => {
    expect(await status('2026-12-30T10:00')).toBe('営業中')
  })
  it('AC-0002-13 2026-12-31T10:00（12/31）は「本日休業」', async () => {
    expect(await status('2026-12-31T10:00')).toBe('本日休業')
  })
  it('AC-0002-14 2027-01-03T23:59（1/3 の最後）は「本日休業」', async () => {
    expect(await status('2027-01-03T23:59')).toBe('本日休業')
  })
  it('AC-0002-15 2027-01-04T10:00（1/4）は「営業中」', async () => {
    expect(await status('2027-01-04T10:00')).toBe('営業中')
  })
  it('AC-0002-16 2027-01-05T10:00（1/5（火））は「本日休業」', async () => {
    expect(await status('2027-01-05T10:00')).toBe('本日休業')
  })
  it('AC-0002-17 2027-01-11T10:00（成人の日（祝日は関係ない））は「営業中」', async () => {
    expect(await status('2027-01-11T10:00')).toBe('営業中')
  })
  it('AC-0002-18 端末の時差が UTC でも日本時間で判定する', async () => {
    // 端末の時差が UTC であることは vite.config.ts の TZ で作る（ここで前提を確かめる）
    // Given：端末の時差が UTC（ローカルは 12/13 23:30 で、日本時間の 12/14 8:30 とは違う）
    expect(new Date('2026-12-13T23:30:00Z').getDate()).toBe(13)
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-12-13T23:30:00Z'))
    const w = await open('/') // 日時は差し替えない（?now= なし）
    expect(w.get('[data-testid="open-status"]').text()).toBe('営業中')
  })
})

describe('FEAT-0002 営業日の判定（部品）', () => {
  it('（補足）定休日は毎週火曜と、15〜21 日の水曜', () => {
    const d = (s: string) => toJapanDateTime(s + 'T10:00')
    expect(isRegularHoliday(d('2026-12-15'))).toBe(true)
    expect(isRegularHoliday(d('2026-12-16'))).toBe(true)
    expect(isRegularHoliday(d('2026-12-09'))).toBe(false)
    expect(isRegularHoliday(d('2026-12-23'))).toBe(false)
  })
  it('（補足）年末年始は 12/31〜1/3', () => {
    const d = (s: string) => toJapanDateTime(s + 'T10:00')
    expect([ '2026-12-30', '2026-12-31', '2027-01-01', '2027-01-03', '2027-01-04' ].map((s) => isYearEndHoliday(d(s)))).toEqual([false, true, true, true, false])
    expect(isBusinessDay(d('2026-12-31'))).toBe(false)
  })
  it('（補足）休みが重なる日は休み（火曜が年末年始に重なる 2030-12-31）', () => {
    expect(openStatus(toJapanDateTime('2030-12-31T10:00'))).toBe('本日休業')
  })
})

describe('FEAT-0002 営業時間と定休日（REQ-0002-02）', () => {
  it('AC-0002-19 店舗案内に営業時間・定休日・年末年始が出る', async () => {
    const w = await open('/shop')
    expect(w.get('[data-testid="shop-hours"]').text()).toContain('8:00〜18:00')
    const rows = w.get('[data-testid="shop-closed-days"]').findAll('li').map((li) => li.text())
    expect(rows).toHaveLength(3)
    expect(rows[0]).toContain('毎週火曜日')
    expect(rows[1]).toContain('毎月第 3 水曜日')
    // 年末年始は、定休日とは別の行
    expect(rows[2]).toContain('12 月 31 日〜1 月 3 日')
    expect(rows[2]).not.toContain('毎週火曜日')
    expect(rows[2]).not.toContain('毎月第 3 水曜日')
  })
  it('（補足）店舗案内に住所と電話番号が出る', async () => {
    const w = await open('/shop')
    expect(w.get('[data-testid="shop-address"]').text()).toBe('架空県こむぎ市中央 1-2-3')
    expect(w.get('[data-testid="shop-phone"]').text()).toBe('000-0000-0000')
  })
})

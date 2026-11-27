import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import { appRoutes } from '../routes'
import App from '../app/App.vue'

async function openShop() {
  const router = createRouter({ history: createMemoryHistory(), routes: appRoutes(true) })
  router.push('/shop?now=2026-12-14T10:00')
  await router.isReady()
  return mount(App, { global: { plugins: [router] } })
}

describe('FEAT-0003 店の場所と営業時間を知る', () => {
  it('AC-0003-01: shop-hours に「8:00」と「18:00」が含まれる', async () => {
    const w = await openShop()
    const text = w.get('[data-testid="shop-hours"]').text()
    expect(text).toContain('8:00〜18:00')
    expect(text).toMatch(/(^|[^0-9])8:00/)
    expect(text).toContain('18:00')
  })
  it('AC-0003-02: shop-closed-days に、毎週火曜日・毎月第 3 水曜日と、年末年始の休みが別の項で含まれる', async () => {
    const w = await openShop()
    const box = w.get('[data-testid="shop-closed-days"]')
    const items = box.findAll('li').map((li) => li.text())
    expect(items.some((t) => t.includes('毎週火曜日'))).toBe(true)
    expect(items.some((t) => t.includes('毎月第 3 水曜日'))).toBe(true)
    const newYear = items.filter((t) => t.includes('12月31日〜1月3日'))
    expect(newYear).toHaveLength(1)
    expect(newYear[0]).not.toContain('毎週火曜日')
  })
  it('AC-0003-03: shop-address と shop-tel に、住所と電話番号が含まれる', async () => {
    const w = await openShop()
    expect(w.get('[data-testid="shop-address"]').text()).toContain('架空県こむぎ市中央 1-2-3')
    expect(w.get('[data-testid="shop-tel"]').text()).toContain('000-0000-0000')
    expect(w.get('[data-testid="shop-tel"]').attributes('href')).toBe('tel:00000000000')
  })
})

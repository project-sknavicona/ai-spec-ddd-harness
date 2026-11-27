import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import { appRoutes } from '../routes'
import App from '../app/App.vue'

async function openProducts(now: string) {
  const router = createRouter({ history: createMemoryHistory(), routes: appRoutes(true) })
  router.push(`/products?now=${now}`)
  await router.isReady()
  return mount(App, { global: { plugins: [router] } })
}

const names = (w: Awaited<ReturnType<typeof openProducts>>) =>
  w.findAll('[data-testid="product-item"]').map((i) => i.get('[data-testid="product-name"]').text())

describe('FEAT-0002 売っている商品と値段を知る', () => {
  it('AC-0002-01: 2026-11-30 は 4 つで、シュトーレンは無い', async () => {
    const w = await openProducts('2026-11-30T10:00')
    expect(w.findAll('[data-testid="product-item"]')).toHaveLength(4)
    expect(names(w)).toEqual(['角食パン', 'クロワッサン', 'こしあんぱん', 'メロンパン'])
  })
  it('AC-0002-02: 2026-12-01 は 5 つで、products.json の並びである', async () => {
    const w = await openProducts('2026-12-01T10:00')
    expect(w.findAll('[data-testid="product-item"]')).toHaveLength(5)
    expect(names(w)).toEqual(['角食パン', 'クロワッサン', 'こしあんぱん', 'メロンパン', 'シュトーレン'])
  })
  it('AC-0002-03: 2026-12-25 は 5 つで、シュトーレンがある', async () => {
    const w = await openProducts('2026-12-25T10:00')
    expect(names(w)).toHaveLength(5)
    expect(names(w)).toContain('シュトーレン')
  })
  it('AC-0002-04: 2026-12-26 は 4 つで、シュトーレンは無い', async () => {
    const w = await openProducts('2026-12-26T10:00')
    expect(names(w)).toHaveLength(4)
    expect(names(w)).not.toContain('シュトーレン')
  })
  it('AC-0002-05: 2027-12-10 は 5 つで、シュトーレンがある（毎年くり返す）', async () => {
    const w = await openProducts('2027-12-10T10:00')
    expect(names(w)).toContain('シュトーレン')
    expect(names(w)).toHaveLength(5)
  })
  it('AC-0002-06: 税込みの価格は「302 円（税込）」の書き方で出る', async () => {
    const w = await openProducts('2026-12-14T10:00')
    const pairs = w.findAll('[data-testid="product-item"]').map((i) => [
      i.get('[data-testid="product-name"]').text(),
      i.get('[data-testid="product-price"]').text(),
    ])
    expect(pairs).toEqual([
      ['角食パン', '302 円（税込）'],
      ['クロワッサン', '248 円（税込）'],
      ['こしあんぱん', '210 円（税込）'],
      ['メロンパン', '378 円（税込）'],
      ['シュトーレン', '1,620 円（税込）'],
    ])
  })
})

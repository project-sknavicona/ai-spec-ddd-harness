import { afterEach, describe, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import ProductsPage from '../../src/products/ProductsPage.vue'
import type { Product } from '../../src/products/domain/product'
import catalog from '../../content/products.json'

async function open(path: string, products?: Product[]) {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/products', component: ProductsPage, props: products ? { products } : {} }],
  })
  router.push(path)
  await router.isReady()
  const wrapper = mount(ProductsPage, { props: products ? { products } : {}, global: { plugins: [router] } })
  await flushPromises()
  return wrapper
}
const names = (w: Awaited<ReturnType<typeof open>>) => w.findAll('[data-testid="product-name"]').map((n) => n.text())
const prices = (w: Awaited<ReturnType<typeof open>>) => w.findAll('[data-testid="product-price"]').map((n) => n.text())
const WITH_STOLLEN = ['角食パン', 'クロワッサン', 'こしあんぱん', 'メロンパン', 'シュトーレン']
const WITHOUT = ['角食パン', 'クロワッサン', 'こしあんぱん', 'メロンパン']

afterEach(() => vi.useRealTimers())

describe('FEAT-0001 商品と税込み価格', () => {
  it('AC-0001-01 products.json のとおり 5 つがこの順に出る', async () => {
    const w = await open('/products?now=2026-12-14T10:00')
    expect(names(w)).toEqual(WITH_STOLLEN)
    expect(w.findAll('[data-testid="product-item"]')).toHaveLength(5)
  })
  it('AC-0001-02 期間の初日（12/01 0:00）はシュトーレンが出る', async () => {
    expect(names(await open('/products?now=2026-12-01T00:00'))).toContain('シュトーレン')
  })
  it('AC-0001-03 期間の最終日（12/25 23:59）はシュトーレンが出る', async () => {
    expect(names(await open('/products?now=2026-12-25T23:59'))).toContain('シュトーレン')
  })
  it('AC-0001-04 11/30 23:59 はシュトーレンが出ない', async () => {
    expect(names(await open('/products?now=2026-11-30T23:59'))).toEqual(WITHOUT)
  })
  it('AC-0001-05 12/26 0:00 はシュトーレンが出ない', async () => {
    expect(names(await open('/products?now=2026-12-26T00:00'))).toEqual(WITHOUT)
  })
  it('AC-0001-06 翌年も期間はくり返す', async () => {
    expect(names(await open('/products?now=2027-12-10T10:00'))).toContain('シュトーレン')
  })
  it('AC-0001-07 端末の時差が UTC でも日本時間で判定する', async () => {
    // Given：端末の時差が UTC（ローカルの日付は 11/30 で、日本時間の 12/01 とは違う）
    expect(new Date('2026-11-30T15:00:00Z').getDate()).toBe(30)
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-11-30T15:00:00Z'))
    expect(names(await open('/products'))).toContain('シュトーレン')
  })
  it('AC-0001-08 年をまたぐ期間（12-20〜01-10）', async () => {
    const data: Product[] = [{ id: 'x', name: '年越し', price: 100, from: '12-20', to: '01-10' }]
    expect(names(await open('/products?now=2026-12-19T10:00', data))).toEqual([])
    expect(names(await open('/products?now=2026-12-20T10:00', data))).toEqual(['年越し'])
    expect(names(await open('/products?now=2027-01-10T10:00', data))).toEqual(['年越し'])
    expect(names(await open('/products?now=2027-01-11T10:00', data))).toEqual([])
  })
  it('AC-0001-09 税込み価格の書き方', async () => {
    const w = await open('/products?now=2026-12-14T10:00')
    expect(prices(w)).toEqual(['302 円（税込）', '248 円（税込）', '210 円（税込）', '378 円（税込）', '1,620 円（税込）'])
  })
  it('AC-0001-10 販売中の商品が無いときは知らせる', async () => {
    const data = (catalog as Product[]).filter((p) => p.from)
    const w = await open('/products?now=2026-06-01T10:00', data)
    expect(w.findAll('[data-testid="product-item"]')).toHaveLength(0)
    expect(w.text()).toContain('いま販売中の商品はありません')
  })
})

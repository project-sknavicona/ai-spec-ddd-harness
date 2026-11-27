import { describe, it, expect } from 'vitest'
import { mount } from '@vue/test-utils'
import ProductsView from '../../src/catalog/ProductsView.vue'

const at = (iso: string) => {
  const [year, month, day] = iso.slice(0, 10).split('-').map(Number)
  return { year, month, day }
}
const items = (iso: string) => {
  const w = mount(ProductsView, { props: { now: at(iso) } })
  return w.findAll('[data-testid="product-item"]').map((i) => ({
    name: i.get('[data-testid="product-name"]').text(),
    price: i.get('[data-testid="product-price"]').text(),
  }))
}

describe('FEAT-0003 商品と価格', () => {
  it('AC-0003-01 10/1 は 4 つで、商品表の並び', () => {
    expect(items('2026-10-01T10:00').map((i) => i.name)).toEqual([
      '角食パン',
      'クロワッサン',
      'こしあんぱん',
      'メロンパン',
    ])
  })
  it('AC-0003-02 税込みの価格は 8 % をかけ、1 円未満を切り捨てる', () => {
    expect(items('2026-10-01T10:00').map((i) => i.price)).toEqual([
      '302 円（税込）',
      '248 円（税込）',
      '210 円（税込）',
      '378 円（税込）',
    ])
  })
  it('AC-0003-03 11/30 はシュトーレンが出ない', () => {
    expect(items('2026-11-30T23:59').map((i) => i.name)).not.toContain('シュトーレン')
  })
  it('AC-0003-04 12/1 はシュトーレンが 5 つ目に出て、1,620 円（税込）', () => {
    const list = items('2026-12-01T00:00')
    expect(list).toHaveLength(5)
    expect(list[4]).toEqual({ name: 'シュトーレン', price: '1,620 円（税込）' })
  })
  it('AC-0003-05 12/25 はシュトーレンが出る', () => {
    expect(items('2026-12-25T23:59').map((i) => i.name)).toContain('シュトーレン')
  })
  it('AC-0003-06 12/26 はシュトーレンが出ない', () => {
    expect(items('2026-12-26T00:00').map((i) => i.name)).not.toContain('シュトーレン')
  })
  it('AC-0003-07 年を持たない月日なので、翌年の 12/14 でも出る', () => {
    expect(items('2027-12-14T10:00').map((i) => i.name)).toContain('シュトーレン')
  })
  it('INV-0002 期間の無い商品は、期間外の日でも出る', () => {
    for (const day of ['2026-01-01T10:00', '2026-07-15T10:00', '2026-12-26T10:00']) {
      expect(items(day).map((i) => i.name)).toEqual(
        expect.arrayContaining(['角食パン', 'クロワッサン', 'こしあんぱん', 'メロンパン']),
      )
    }
  })
})

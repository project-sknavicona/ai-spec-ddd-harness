import { describe, it, expect } from 'vitest'
import { taxIncluded, formatYen } from './money'
import { isOnSale, parseJst } from './sale'
import { currentPrice, isSoldOut, sizeAvailable, type Product } from './product'
import { findProduct, listProducts } from './catalog'
import { currentJst } from '../../app/clock'

const cap = (): Product => findProduct('wool-cap')!

describe('FEAT-0001 商品を見て、サイズを選ぶ', () => {
  it('AC-0001-01 税抜き 7,800 円は「8,580 円（税込）」、1,200 円は「1,320 円（税込）」', () => {
    expect(formatYen(taxIncluded(7800))).toBe('8,580 円（税込）')
    expect(formatYen(taxIncluded(1200))).toBe('1,320 円（税込）')
    expect(currentPrice(findProduct('oversize-shirt')!, '2026-11-27T12:00').price).toBe(8580)
  })

  it('AC-0001-02 2,345 円は 2,579.5 の 1 円未満を切り捨てた 2,579 円', () => {
    expect(taxIncluded(2345)).toBe(2579)
    const p = currentPrice(cap(), '2026-11-27T12:00')
    expect(formatYen(p.price)).toBe('2,579 円（税込）')
    expect(p.onSale).toBe(false)
  })

  it('AC-0001-03 セール中は、セールの値段から計算した 1,980 円と、元の 2,579 円', () => {
    const p = currentPrice(cap(), '2026-12-10T12:00')
    expect(p.onSale).toBe(true)
    expect(p.price).toBe(1980)
    expect(p.originalPrice).toBe(2579)
  })

  it('AC-0001-04 セールの境目（開始日時を含み、終了日時の分の終わりまで）', () => {
    const sale = cap().sale!
    expect(isOnSale(sale, '2026-12-10T00:00')).toBe(true)
    expect(isOnSale(sale, '2026-12-15T23:59:59')).toBe(true)
    expect(isOnSale(sale, '2026-12-16T00:00')).toBe(false)
    expect(isOnSale(sale, '2026-12-09T23:59:59')).toBe(false)
  })

  it('AC-0001-04 日本時間で判定する（日本時間の日時として読む）', () => {
    expect(parseJst('2026-12-10T00:00')).toBe(Date.UTC(2026, 11, 9, 15, 0))
  })

  it('AC-0001-05 セール期間の外では、元の値段は出さない', () => {
    const p = currentPrice(cap(), '2026-12-16T12:00')
    expect(p.onSale).toBe(false)
    expect(p.originalPrice).toBeUndefined()
    expect(p.price).toBe(2579)
  })

  it('AC-0001-06 在庫 0 のサイズだけ選べない', () => {
    const shirt = findProduct('oversize-shirt')!
    expect(sizeAvailable(shirt, 'S')).toBe(true)
    expect(sizeAvailable(shirt, 'M')).toBe(false)
    expect(sizeAvailable(shirt, 'L')).toBe(true)
    expect(isSoldOut(shirt)).toBe(false)
  })

  it('AC-0001-07 すべてのサイズが 0 なら売り切れ', () => {
    const sneaker = findProduct('leather-sneaker')!
    expect(isSoldOut(sneaker)).toBe(true)
    expect(listProducts().map((p) => p.id)).toContain('leather-sneaker')
  })

  it('AC-0001-04 URL の now が無いときは、今の時刻を日本時間に直して使う（UTC 2026-12-09T15:00 は日本時間 12-10T00:00）', () => {
    const jst = currentJst(new Date(Date.UTC(2026, 11, 9, 15, 0, 0)))
    expect(jst).toBe('2026-12-10T00:00:00')
    expect(isOnSale(cap().sale!, jst)).toBe(true)
    expect(isOnSale(cap().sale!, currentJst(new Date(Date.UTC(2026, 11, 9, 14, 59, 59))))).toBe(false)
  })

  it('AC-0001-04 now の書き方が正しくないときは、セール中として扱わない', () => {
    expect(isOnSale(cap().sale!, 'あしたの昼')).toBe(false)
  })
})

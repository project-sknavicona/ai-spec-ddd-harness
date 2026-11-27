import { describe, expect, it } from 'vitest'
import { formatPrice, priceWithTax } from '../../src/products/domain/product'
import { toJapanDate } from '../../src/products/domain/japan-time'

describe('FEAT-0001 税込み価格の計算（REQ-0001-02）', () => {
  it('AC-0001-09 整数で 1.08 倍して 1 円未満を切り捨てる', () => {
    expect([280, 230, 195, 350, 1500].map(priceWithTax)).toEqual([302, 248, 210, 378, 1620])
    expect(priceWithTax(100)).toBe(108)
    expect(priceWithTax(99)).toBe(106)
  })
  it('AC-0001-09 3 桁ごとにコンマを付ける', () => {
    expect(formatPrice(1620)).toBe('1,620 円（税込）')
    expect(formatPrice(302)).toBe('302 円（税込）')
  })
})

describe('FEAT-0001 日本時間の今日（REQ-0001-01）', () => {
  it('AC-0001-07 UTC の時刻を日本時間の月日に直す', () => {
    expect(toJapanDate(new Date('2026-11-30T15:00:00Z'))).toEqual({ month: 12, day: 1 })
    expect(toJapanDate(new Date('2026-11-30T14:59:00Z'))).toEqual({ month: 11, day: 30 })
  })
  it('差し替えの日時（日本時間）はそのまま月日にする', () => {
    expect(toJapanDate('2026-12-14T10:00')).toEqual({ month: 12, day: 14 })
  })
})

import { describe, expect, it } from 'vitest'
import {
  articles,
  formatDate,
  formatPrice,
  parseJst,
  pickFeatured,
  priceWithTax,
  publishedArticles,
  resolveNow,
} from './articles'

const at = (s: string) => parseJst(s)!

describe('priceWithTax', () => {
  it('税込み・1 円未満切り捨て', () => {
    expect(priceWithTax(48000)).toBe(52800)
    expect(priceWithTax(2345)).toBe(2579)
    expect(priceWithTax(3980)).toBe(4378)
    expect(priceWithTax(12000)).toBe(13200)
  })
  it('表示', () => {
    expect(formatPrice(48000)).toBe('52,800 円（税込）')
    expect(formatPrice(2345)).toBe('2,579 円（税込）')
  })
})

describe('parseJst', () => {
  it('日本時間として読む', () => {
    expect(parseJst('2026-12-10T12:00')!.toISOString()).toBe('2026-12-10T03:00:00.000Z')
  })
  it('読めない値は null', () => {
    for (const v of ['', 'abc', '2026-02-30T10:00', '2026-13-01T00:00', '2026-12-10', '2026-12-10T25:00', undefined])
      expect(parseJst(v)).toBeNull()
  })
  it('resolveNow は読めなければ実際の時刻', () => {
    const real = new Date('2026-01-01T00:00:00Z')
    expect(resolveNow('xxx', real)).toBe(real)
    expect(resolveNow(undefined, real)).toBe(real)
    expect(resolveNow(['2026-12-10T12:00'], real).toISOString()).toBe('2026-12-10T03:00:00.000Z')
  })
})

describe('公開の判定', () => {
  it('公開日時ちょうどから公開、それ以前は非公開', () => {
    const ids = (s: string) => publishedArticles(articles, at(s)).map((a) => a.id)
    expect(ids('2026-12-10T11:59')).not.toContain('boots-guide')
    expect(ids('2026-12-10T12:00')).toContain('boots-guide')
    expect(ids('2026-12-10T12:00')).not.toContain('party-dress')
  })
  it('新しい順', () => {
    expect(publishedArticles(articles, at('2026-12-10T12:00')).map((a) => a.id)).toEqual([
      'boots-guide',
      'winter-lip',
      'knit-care',
      'coat-length',
      'vintage-tokyo',
    ])
  })
  it('ピックアップは公開済みの featured のみ', () => {
    expect(pickFeatured(articles, at('2026-11-27T00:00'))).toBeUndefined()
    expect(pickFeatured(articles, at('2026-11-28T07:00'))?.id).toBe('vintage-tokyo')
  })
})

describe('formatDate', () => {
  it('日本語表記', () => expect(formatDate('2026-12-01T07:00')).toBe('2026年12月1日'))
})

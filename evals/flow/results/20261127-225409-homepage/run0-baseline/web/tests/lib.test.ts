import { describe, expect, it } from 'vitest'
import { parseNowParam, realNow, toIsoDate } from '../src/lib/jst'
import { isClosedDay, openStatus, replyByDate } from '../src/lib/shop'
import { formatPrice, isOnSale, products, productsOn } from '../src/lib/products'
import { validateContact } from '../src/lib/contact'

const dt = (s: string) => parseNowParam(s)!

describe('jst', () => {
  it('now パラメータを読む／不正は null', () => {
    expect(dt('2026-12-14T10:00')).toEqual({ year: 2026, month: 12, day: 14, hour: 10, minute: 0 })
    expect(parseNowParam('2026-02-30T10:00')).toBeNull()
    expect(parseNowParam('abc')).toBeNull()
    expect(parseNowParam(undefined)).toBeNull()
  })
  it('実時刻を日本時間にする', () => {
    expect(realNow(new Date('2026-12-14T16:30:00Z'))).toMatchObject({ month: 12, day: 15, hour: 1, minute: 30 })
  })
})

describe('営業状態', () => {
  it('営業時間の境界', () => {
    expect(openStatus(dt('2026-12-14T07:59'))).toBe('off-hours')
    expect(openStatus(dt('2026-12-14T08:00'))).toBe('open')
    expect(openStatus(dt('2026-12-14T17:59'))).toBe('open')
    expect(openStatus(dt('2026-12-14T18:00'))).toBe('off-hours')
  })
  it('定休日', () => {
    expect(isClosedDay(dt('2026-12-15'.concat('T00:00')))).toBe(true) // 火
    expect(isClosedDay(dt('2026-12-16T00:00'))).toBe(true) // 第3水
    expect(isClosedDay(dt('2026-12-09T00:00'))).toBe(false) // 第2水
    expect(isClosedDay(dt('2026-12-23T00:00'))).toBe(false) // 第4水
    expect(isClosedDay(dt('2026-11-15T00:00'))).toBe(false) // 日。15日だが水曜でない
    expect(openStatus(dt('2026-12-31T10:00'))).toBe('closed')
    expect(openStatus(dt('2027-01-03T10:00'))).toBe('closed')
    expect(isClosedDay(dt('2027-01-04T00:00'))).toBe(false) // 月
    expect(isClosedDay(dt('2026-12-30T00:00'))).toBe(false) // 水（第5）
  })
})

describe('返信の目安', () => {
  const by = (s: string) => toIsoDate(replyByDate(dt(s)))
  it('通常', () => expect(by('2026-12-14T10:00')).toBe('2026-12-19')) // 火・第3水を飛ばす
  it('休みの日に受付', () => expect(by('2026-12-15T10:00')).toBe('2026-12-19'))
  it('年末年始をまたぐ', () => expect(by('2026-12-29T10:00')).toBe('2027-01-06'))
})

describe('商品', () => {
  it('税込み価格（8%・切り捨て・コンマ）', () => {
    expect(formatPrice(280)).toBe('302円（税込）')
    expect(formatPrice(195)).toBe('210円（税込）')
    expect(formatPrice(1500)).toBe('1,620円（税込）')
  })
  it('シュトーレンは 12/1〜12/25 だけ', () => {
    const s = products.find((p) => p.id === 'stollen')!
    expect(isOnSale(s, { year: 2026, month: 11, day: 30 })).toBe(false)
    expect(isOnSale(s, { year: 2026, month: 12, day: 1 })).toBe(true)
    expect(isOnSale(s, { year: 2026, month: 12, day: 25 })).toBe(true)
    expect(isOnSale(s, { year: 2026, month: 12, day: 26 })).toBe(false)
    expect(productsOn({ year: 2026, month: 11, day: 30 })).toHaveLength(4)
  })
})

describe('問い合わせの検証', () => {
  it('正常', () => {
    expect(validateContact({ name: '山田', email: 'a@example.com', message: 'こんにちは' })).toEqual([])
  })
  it('必須と形式', () => {
    const e = validateContact({ name: ' ', email: 'abc', message: '' })
    expect(e.map((x) => x.field)).toEqual(['name', 'email', 'message'])
  })
  it('1,000 字まで', () => {
    const ok = validateContact({ name: 'a', email: 'a@b.co', message: 'あ'.repeat(1000) })
    const ng = validateContact({ name: 'a', email: 'a@b.co', message: 'あ'.repeat(1001) })
    expect(ok).toEqual([])
    expect(ng).toHaveLength(1)
  })
})

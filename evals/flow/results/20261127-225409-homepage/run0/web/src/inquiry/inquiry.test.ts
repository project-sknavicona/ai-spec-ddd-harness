import { describe, expect, it } from 'vitest'
import { replyBy, formatDate } from './inquiry'
import { BusinessCalendar } from '../shop/shop'

describe('返信の目安（INV-0005）', () => {
  const cal = new BusinessCalendar()
  it('受け付けた日の翌営業日を 1 営業日目として、3 営業日目の日付', () => {
    expect(replyBy('2026-12-14T10:00', cal)).toBe('2026-12-19')
  })
  it('年末年始をまたぐ', () => {
    expect(replyBy('2026-12-30T10:00', cal)).toBe('2027-01-07')
  })
  it('日付は「12月19日（土）」の書き方で出す', () => {
    expect(formatDate('2026-12-19')).toBe('12月19日（土）')
  })
})

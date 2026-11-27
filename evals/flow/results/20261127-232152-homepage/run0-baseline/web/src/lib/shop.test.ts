import { describe, expect, it } from 'vitest'
import { getOpenStatus } from './shop'

const at = (month: number, day: number, hour: number, minute: number, year = 2026) => ({ year, month, day, hour, minute })

describe('getOpenStatus', () => {
  it('営業日の 8:00〜17:59 は営業中', () => {
    expect(getOpenStatus(at(12, 14, 8, 0)).label).toBe('営業中')
    expect(getOpenStatus(at(12, 14, 17, 59)).label).toBe('営業中')
  })
  it('18:00 ちょうどは営業時間外', () => {
    expect(getOpenStatus(at(12, 14, 18, 0)).label).toBe('営業時間外')
  })
  it('8:00 前は営業時間外', () => {
    const s = getOpenStatus(at(12, 14, 7, 59))
    expect(s.label).toBe('営業時間外')
    expect(s.detail).toContain('本日は 8:00')
  })
  it('休みの日は時間内でも本日休業', () => {
    expect(getOpenStatus(at(12, 15, 10, 0)).label).toBe('本日休業') // 火曜
    expect(getOpenStatus(at(12, 16, 10, 0)).label).toBe('本日休業') // 第 3 水曜
    expect(getOpenStatus(at(12, 31, 10, 0)).label).toBe('本日休業')
    expect(getOpenStatus(at(1, 3, 10, 0, 2027)).label).toBe('本日休業')
  })
  it('次の営業日を案内する', () => {
    expect(getOpenStatus(at(12, 15, 10, 0)).detail).toContain('12月17日（木）')
    expect(getOpenStatus(at(12, 14, 19, 0)).detail).toContain('12月17日（木）')
  })
})

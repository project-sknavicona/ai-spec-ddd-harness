import { describe, expect, it } from 'vitest'
import { fromEpoch, isClosedDay, nextBusinessDay, parseJst, replyByDate, toIsoDate } from './calendar'

const d = (year: number, month: number, day: number) => ({ year, month, day })

describe('isClosedDay', () => {
  it('毎週火曜は休み', () => {
    expect(isClosedDay(d(2026, 12, 15))).toBe(true)
    expect(isClosedDay(d(2026, 12, 8))).toBe(true)
  })
  it('第 3 水曜（15〜21 日の水曜）は休み、それ以外の水曜は営業', () => {
    expect(isClosedDay(d(2026, 12, 16))).toBe(true)
    expect(isClosedDay(d(2026, 12, 9))).toBe(false)
    expect(isClosedDay(d(2026, 12, 23))).toBe(false)
    expect(isClosedDay(d(2026, 7, 15))).toBe(true) // 水曜・15 日
    expect(isClosedDay(d(2026, 4, 22))).toBe(false) // 水曜・22 日
  })
  it('年末年始 12/31〜1/3 は休み', () => {
    for (const x of [d(2026, 12, 31), d(2027, 1, 1), d(2027, 1, 3)]) expect(isClosedDay(x)).toBe(true)
    expect(isClosedDay(d(2026, 12, 30))).toBe(false)
    expect(isClosedDay(d(2027, 1, 4))).toBe(false) // 月曜
  })
  it('祝日でも曜日で決める', () => {
    expect(isClosedDay(d(2026, 11, 3))).toBe(true) // 文化の日・火曜
    expect(isClosedDay(d(2026, 11, 23))).toBe(false) // 勤労感謝の日・月曜
  })
})

describe('replyByDate', () => {
  it('2026-12-14 受付 → 12-19（火・第 3 水を飛ばす）', () => {
    expect(toIsoDate(replyByDate(d(2026, 12, 14)))).toBe('2026-12-19')
  })
  it('休みの日の受付も翌営業日から数える', () => {
    expect(toIsoDate(replyByDate(d(2026, 12, 15)))).toBe('2026-12-19') // 火曜受付
  })
  it('年末年始をまたぐ', () => {
    // 12/29(火)は休み。12/30(水)=1、1/4(月)=2、1/5(火)は休み、1/6(水)=3
    expect(toIsoDate(replyByDate(d(2026, 12, 29)))).toBe('2027-01-06')
  })
  it('nextBusinessDay は当日を含まない', () => {
    expect(toIsoDate(nextBusinessDay(d(2026, 12, 14)))).toBe('2026-12-17')
  })
})

describe('日時の読み取り', () => {
  it('?now の形式', () => {
    expect(parseJst('2026-12-14T10:00')).toEqual({ year: 2026, month: 12, day: 14, hour: 10, minute: 0 })
    expect(parseJst('2026-12-14')).toMatchObject({ hour: 0, minute: 0 })
    expect(parseJst('2026-02-30T10:00')).toBeNull()
    expect(parseJst('2026-12-14T25:00')).toBeNull()
    expect(parseJst('abc')).toBeNull()
    expect(parseJst(undefined)).toBeNull()
  })
  it('実時刻は日本時間に直す', () => {
    expect(fromEpoch(Date.UTC(2026, 11, 14, 15, 30))).toMatchObject({ month: 12, day: 15, hour: 0, minute: 30 })
  })
})

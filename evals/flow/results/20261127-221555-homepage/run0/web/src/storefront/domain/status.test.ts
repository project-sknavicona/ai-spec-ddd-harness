import { describe, it, expect } from 'vitest'
import { parseJst } from './jst'
import { openStatus, nextOpen } from './status'

const at = (s: string) => parseJst(s)!

describe('営業日・休みの日の判定', () => {
  it('AC-0001-02 営業時間の境界（7:59 は時間外、8:00 と 17:59 は営業中、18:00 は時間外）', () => {
    expect(openStatus(at('2026-12-14T07:59'), [])).toBe('closed_hours')
    expect(openStatus(at('2026-12-14T08:00'), [])).toBe('open')
    expect(openStatus(at('2026-12-14T17:59'), [])).toBe('open')
    expect(openStatus(at('2026-12-14T18:00'), [])).toBe('closed_hours')
  })

  it('AC-0001-03 火曜・第 3 水曜・年末年始は本日休業', () => {
    for (const now of [
      '2026-12-15T10:00', // 火曜
      '2026-12-16T10:00', // 第 3 水曜
      '2027-12-15T10:00', // 15 日の水曜
      '2026-12-31T10:00',
      '2027-01-03T10:00',
    ]) {
      expect(openStatus(at(now), []), now).toBe('closed_day')
    }
  })

  it('AC-0001-04 第 2・第 4 水曜・1/4・祝日の月曜は営業中', () => {
    for (const now of [
      '2026-12-09T10:00', // 第 2 水曜
      '2026-12-23T10:00', // 第 4 水曜
      '2027-01-04T10:00',
      '2026-11-23T10:00', // 祝日の月曜
    ]) {
      expect(openStatus(at(now), []), now).toBe('open')
    }
  })
})

describe('AC-0001-05〜07 次に営業する日時', () => {
  it('AC-0001-05 月曜 18:00 の次は 12-17 木曜 8:00', () => {
    expect(nextOpen(at('2026-12-14T18:00'), [])).toEqual({ date: '2026-12-17', time: '08:00' })
  })
  it('AC-0001-06 月曜 7:00 の次は本日 8:00', () => {
    expect(nextOpen(at('2026-12-14T07:00'), [])).toEqual({ date: '2026-12-14', time: '08:00' })
  })
  it('AC-0001-07 火曜（休み）の次は 12-17 木曜 8:00', () => {
    expect(nextOpen(at('2026-12-15T10:00'), [])).toEqual({ date: '2026-12-17', time: '08:00' })
  })
})

describe('AC-0001-13 臨時休業', () => {
  it('足した日は本日休業、足さなければ営業中', () => {
    expect(openStatus(at('2026-12-17T10:00'), ['2026-12-17'])).toBe('closed_day')
    expect(openStatus(at('2026-12-17T10:00'), [])).toBe('open')
  })
})

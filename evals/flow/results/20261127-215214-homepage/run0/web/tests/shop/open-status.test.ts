import { describe, it, expect } from 'vitest'
import { parseJst } from '../../src/shop/jst'
import { openStatus } from '../../src/shop/calendar'

const at = (s: string) => openStatus(parseJst(s)!)

describe('FEAT-0001 今日の店の状態', () => {
  it('AC-0001-01 月曜 10:00 は営業中', () => {
    expect(at('2026-12-14T10:00').kind).toBe('open')
  })
  it('AC-0001-02 7:59 は営業時間外', () => {
    expect(at('2026-12-14T07:59').kind).toBe('outside')
  })
  it('AC-0001-03 8:00 は営業中', () => {
    expect(at('2026-12-14T08:00').kind).toBe('open')
  })
  it('AC-0001-04 17:59 は営業中', () => {
    expect(at('2026-12-14T17:59').kind).toBe('open')
  })
  it('AC-0001-05 18:00 は営業時間外', () => {
    expect(at('2026-12-14T18:00').kind).toBe('outside')
  })
  it('AC-0001-06 火曜は本日休業', () => {
    expect(at('2026-12-15T10:00').kind).toBe('closed')
  })
  it('AC-0001-07 15〜21 日の水曜は本日休業', () => {
    expect(at('2026-12-16T10:00').kind).toBe('closed')
  })
  it('AC-0001-08 9 日の水曜は営業中', () => {
    expect(at('2026-12-09T10:00').kind).toBe('open')
  })
  it('AC-0001-09 12/31 は本日休業', () => {
    expect(at('2026-12-31T10:00').kind).toBe('closed')
  })
  it('AC-0001-10 1/3 は本日休業', () => {
    expect(at('2027-01-03T10:00').kind).toBe('closed')
  })
  it('AC-0001-11 1/4 月曜は営業中', () => {
    expect(at('2027-01-04T10:00').kind).toBe('open')
  })
  it('AC-0001-12 祝日の月曜は営業中', () => {
    expect(at('2026-11-23T10:00').kind).toBe('open')
  })
  it('AC-0001-13 お盆は営業中', () => {
    expect(at('2026-08-13T10:00').kind).toBe('open')
  })
  it('AC-0001-14 定休日の夜は営業時間外ではなく本日休業', () => {
    expect(at('2026-12-15T19:00').kind).toBe('closed')
  })
  it('AC-0001-16 月曜の閉店後の次は 12/17（木）8:00', () => {
    expect(at('2026-12-14T19:00').next).toEqual({ month: 12, day: 17, weekday: '木' })
  })
  it('AC-0001-17 開店前の次は同じ日の 8:00', () => {
    expect(at('2026-12-14T07:00').next).toEqual({ month: 12, day: 14, weekday: '月' })
  })
  it('AC-0001-18 12/31 の次は 1/4（月）', () => {
    expect(at('2026-12-31T10:00').next).toEqual({ month: 1, day: 4, weekday: '月' })
  })
  it('AC-0001-19 営業中は次の営業日時が無い', () => {
    expect(at('2026-12-14T10:00').next).toBeUndefined()
  })
  it('AC-0001-20 火曜と年末年始が重なる 2030-12-31 は本日休業', () => {
    expect(at('2030-12-31T10:00').kind).toBe('closed')
  })
  it('AC-0001-21 14 日の水曜は営業中', () => {
    expect(at('2026-10-14T10:00').kind).toBe('open')
  })
  it('AC-0001-22 22 日の水曜は営業中', () => {
    expect(at('2026-07-22T10:00').kind).toBe('open')
  })
})

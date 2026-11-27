import { describe, it, expect } from 'vitest'
import { parseJst, jstFromInstant, formatJa } from './jst'

describe('日本時間の日時（AC-0001 の土台）', () => {
  it('YYYY-MM-DDTHH:mm を読む', () => {
    expect(parseJst('2026-12-14T10:00')).toEqual({ date: '2026-12-14', time: '10:00' })
  })
  it('正しくない値は null', () => {
    for (const s of ['abc', '2026-02-30T10:00', '2026-12-14', '2026-12-14T25:00']) {
      expect(parseJst(s)).toBeNull()
    }
  })
  it('時刻の瞬間を、ブラウザの時間帯に関わらず日本時間にする', () => {
    expect(jstFromInstant(new Date('2026-12-14T01:00:00Z'))).toEqual({ date: '2026-12-14', time: '10:00' })
  })
  it('日付の書き方', () => {
    expect(formatJa('2026-12-17', '08:00')).toBe('12月17日（木）8:00')
  })
})

// 日本時間の日時（YYYY-MM-DDTHH:mm）
export type Instant = string

export type OpenStatus = 'open' | 'afterHours' | 'closedDay'

type Parts = { y: number; m: number; d: number; minute: number }

function parse(instant: Instant): Parts {
  const hit = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})$/.exec(instant)
  if (!hit) throw new Error(`日時の形が正しくありません: ${instant}`)
  const [y, m, d, hh, mm] = hit.slice(1).map(Number)
  return { y, m, d, minute: hh * 60 + mm }
}

// 営業日の暦：毎週火曜日、毎月の第 3 水曜日（15〜21 日の水曜日）、12/31〜1/3 は休み。祝日は関係ない
export class BusinessCalendar {
  isBusinessDay(y: number, m: number, d: number): boolean {
    const weekday = new Date(Date.UTC(y, m - 1, d)).getUTCDay()
    if (weekday === 2) return false
    if (weekday === 3 && d >= 15 && d <= 21) return false
    if (m === 12 && d === 31) return false
    if (m === 1 && d <= 3) return false
    return true
  }
}

// 営業時間：毎日 8:00 以上 18:00 未満（18:00 ちょうどは閉店）
export class BusinessHours {
  readonly openMinute = 8 * 60
  readonly closeMinute = 18 * 60
  contains(minute: number): boolean {
    return minute >= this.openMinute && minute < this.closeMinute
  }
}

export class ShopContact {
  readonly address = '架空県こむぎ市中央 1-2-3'
  readonly phone = '000-0000-0000'
}

export class Shop {
  constructor(
    private readonly calendar = new BusinessCalendar(),
    private readonly hours = new BusinessHours(),
  ) {}

  // 営業日で、かつ営業時間の内なら営業中。営業日で営業時間の外なら営業時間外。営業日でなければ本日休業
  openStatusAt(instant: Instant): OpenStatus {
    const { y, m, d, minute } = parse(instant)
    if (!this.calendar.isBusinessDay(y, m, d)) return 'closedDay'
    return this.hours.contains(minute) ? 'open' : 'afterHours'
  }
}

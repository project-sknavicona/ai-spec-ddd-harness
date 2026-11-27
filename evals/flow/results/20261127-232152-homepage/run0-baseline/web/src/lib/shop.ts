import { type JstDateTime, type YMD, formatMonthDay, isClosedDay, nextBusinessDay } from './calendar'

export const OPEN_HOUR = 8
export const CLOSE_HOUR = 18
export const HOURS_TEXT = '8:00〜18:00'
export const CLOSED_DAYS_TEXT = '毎週火曜日・毎月第3水曜日（15〜21日の水曜日）・12月31日〜1月3日'

export type OpenState = 'closed-day' | 'open' | 'after-hours'

export interface OpenStatus {
  state: OpenState
  label: string
  detail: string
}

/** 18:00 ちょうどは閉店。17:59 までが営業中。 */
export function getOpenStatus(now: JstDateTime): OpenStatus {
  const minutes = now.hour * 60 + now.minute
  const opensAt = OPEN_HOUR * 60
  const closesAt = CLOSE_HOUR * 60
  const nextOpen = (d: YMD) => `次の営業は${formatMonthDay(d)} ${OPEN_HOUR}:00 からです。`

  if (isClosedDay(now)) {
    return { state: 'closed-day', label: '本日休業', detail: nextOpen(nextBusinessDay(now)) }
  }
  if (minutes >= opensAt && minutes < closesAt) {
    return { state: 'open', label: '営業中', detail: `本日は ${CLOSE_HOUR}:00 まで営業しています。` }
  }
  if (minutes < opensAt) {
    return { state: 'after-hours', label: '営業時間外', detail: `本日は ${OPEN_HOUR}:00 から営業します。` }
  }
  return { state: 'after-hours', label: '営業時間外', detail: nextOpen(nextBusinessDay(now)) }
}

import { isClosedDate } from '../shop/calendar'

export interface DateYmd {
  year: number
  month: number
  day: number
}

const WEEKDAYS = ['日', '月', '火', '水', '木', '金', '土']

function addDays({ year, month, day }: DateYmd, n: number): DateYmd {
  const d = new Date(Date.UTC(year, month - 1, day + n))
  return { year: d.getUTCFullYear(), month: d.getUTCMonth() + 1, day: d.getUTCDate() }
}

/** 返信の目安：受け付けた日の翌営業日から数えて 3 営業日目。営業日は shop の休業日でない日。 */
export function replyBy(received: DateYmd): DateYmd {
  let date = received
  let counted = 0
  while (counted < 3) {
    date = addDays(date, 1)
    if (!isClosedDate(date)) counted += 1
  }
  return date
}

export function isoDate({ year, month, day }: DateYmd): string {
  const p = (n: number, w: number) => String(n).padStart(w, '0')
  return `${p(year, 4)}-${p(month, 2)}-${p(day, 2)}`
}

export function japaneseDate({ year, month, day }: DateYmd): string {
  const w = WEEKDAYS[new Date(Date.UTC(year, month - 1, day)).getUTCDay()]
  return `${month}月${day}日（${w}）`
}

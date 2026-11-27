import { addDays, weekday } from '../../storefront/domain/jst'
import { isClosedDay } from '../../storefront/domain/status'

// 返信の目安日（ReplyByDate）：受付日の翌営業日を 1 日目と数えて、3 営業日目。
// 営業日は storefront の営業カレンダーのものを使う（REL-0001）。受付日が休みでも、時刻が何時でも同じ。
export const BUSINESS_DAYS_TO_REPLY = 3

// 日本時間の暦日（YYYY-MM-DD）
export interface ReplyByDate {
  readonly date: string
}

export function replyByDate(receivedDate: string, closedExtra: readonly string[]): string {
  let date = receivedDate
  let counted = 0
  while (counted < BUSINESS_DAYS_TO_REPLY) {
    date = addDays(date, 1)
    if (!isClosedDay(date, closedExtra)) counted++
  }
  return date
}

const WEEK = ['日', '月', '火', '水', '木', '金', '土']

// 例：2026年12月19日（土）
export function formatReplyBy(date: string): string {
  const [y, m, d] = date.split('-').map(Number)
  return `${y}年${m}月${d}日（${WEEK[weekday(date)]}）`
}

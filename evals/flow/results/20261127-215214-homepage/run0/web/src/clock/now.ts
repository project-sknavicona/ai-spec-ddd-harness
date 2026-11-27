import { parseJst, toJst, type JstDateTime } from '../shop/jst'

/**
 * 「今」を日本時間で決める。URL の now が読めればそれを、無い・読めないときは実際の今を使う。
 * shop・catalog・inquiry は、みなこの 1 つの時計から今日を得る。
 */
export function resolveNow(query: unknown, instant: Date): JstDateTime {
  const text = Array.isArray(query) ? query[0] : query
  return (typeof text === 'string' ? parseJst(text) : undefined) ?? toJst(instant)
}

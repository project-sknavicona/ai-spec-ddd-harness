// 「今」の決め方。?now=（日本時間 YYYY-MM-DDTHH:mm）があればその日時、なければ現在の日本時間。
const NOW_PATTERN = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/

export function isValidNow(value: string): boolean {
  if (!NOW_PATTERN.test(value)) return false
  const d = new Date(`${value}:00Z`)
  return !Number.isNaN(d.getTime()) && d.toISOString().startsWith(value)
}

export function currentJst(clock: Date = new Date()): string {
  const jst = new Date(clock.getTime() + 9 * 60 * 60 * 1000)
  return jst.toISOString().slice(0, 16)
}

/** ?now= の値が正しければそれを、そうでなければ現在の日本時間を返す。 */
export function resolveNow(param: unknown, clock: Date = new Date()): string {
  const value = Array.isArray(param) ? param[0] : param
  return typeof value === 'string' && isValidNow(value) ? value : currentJst(clock)
}

/** ?now= の値が正しいときだけ、引き継ぐ値を返す。 */
export function carriedNow(param: unknown): string | undefined {
  const value = Array.isArray(param) ? param[0] : param
  return typeof value === 'string' && isValidNow(value) ? value : undefined
}

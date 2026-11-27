import type { LocationQuery } from 'vue-router'

const JST = new Intl.DateTimeFormat('sv-SE', {
  timeZone: 'Asia/Tokyo',
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hourCycle: 'h23',
})

/** 今の日本時間を YYYY-MM-DDTHH:mm:ss で返す。 */
export function currentJst(date: Date = new Date()): string {
  return JST.format(date).replace(' ', 'T')
}

/** URL の now（日本時間）があればそれ、なければ今の日本時間。 */
export function nowFromQuery(query: LocationQuery): string {
  const q = Array.isArray(query.now) ? query.now[0] : query.now
  return q ? q : currentJst()
}

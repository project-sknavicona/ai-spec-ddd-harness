import type { LocationQuery } from 'vue-router'

/** 確認のための約束：?now=2026-12-14T10:00（日本時間）。無ければ undefined（端末の今を使う）。 */
export function nowOverride(query: LocationQuery): string | undefined {
  const v = query.now
  const s = Array.isArray(v) ? v[0] : v
  return s ? s : undefined
}

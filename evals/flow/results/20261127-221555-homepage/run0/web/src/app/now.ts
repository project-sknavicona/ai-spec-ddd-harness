import { jstFromInstant, parseJst, type Jst } from '../storefront/domain/jst'

// URL の now（日本時間の日時）があればそれを、無い・正しくないときは今の時計を使う
export function resolveNow(nowParam: unknown, clock: () => Date): Jst {
  const raw = Array.isArray(nowParam) ? nowParam[0] : nowParam
  return (typeof raw === 'string' ? parseJst(raw) : null) ?? jstFromInstant(clock())
}

// 画面を移るとき引き継ぐ now（正しい値のときだけ）
export function carriedNow(nowParam: unknown): string | undefined {
  const raw = Array.isArray(nowParam) ? nowParam[0] : nowParam
  return typeof raw === 'string' && parseJst(raw) ? raw : undefined
}

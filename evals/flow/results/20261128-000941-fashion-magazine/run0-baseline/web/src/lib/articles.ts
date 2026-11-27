import raw from '../../content/articles.json'

export interface Article {
  id: string
  title: string
  category: string
  published_at: string
  lead: string
  body: string[]
  credits: Record<string, string>
  items: { name: string; brand: string; price: number }[]
  featured?: boolean
  members_only?: boolean
  sponsored?: boolean
  sponsor?: string
}

export const articles = raw as unknown as Article[]

export const CATEGORIES: Record<string, string> = {
  fashion: 'ファッション',
  beauty: 'ビューティー',
  lifestyle: 'ライフスタイル',
}

export const CREDIT_LABELS: Record<string, string> = {
  photographer: '撮影',
  stylist: 'スタイリング',
}

const DATETIME = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/

/** 日本時間の日時文字列（例 2026-12-10T12:00）を Date にする。読めなければ null。 */
export function parseJst(value: unknown): Date | null {
  if (typeof value !== 'string') return null
  const m = DATETIME.exec(value)
  if (!m) return null
  const [y, mo, d, h, mi, s] = m.slice(1).map((v) => (v === undefined ? 0 : Number(v)))
  // 存在しない日付（2月30日など）は繰り上がるので、往復して確かめる
  const utc = new Date(Date.UTC(y, mo - 1, d, h, mi, s))
  if (
    utc.getUTCFullYear() !== y ||
    utc.getUTCMonth() !== mo - 1 ||
    utc.getUTCDate() !== d ||
    utc.getUTCHours() !== h ||
    utc.getUTCMinutes() !== mi ||
    utc.getUTCSeconds() !== s
  ) {
    return null
  }
  return new Date(utc.getTime() - 9 * 3600 * 1000)
}

/** ?now= の値（配列なら先頭）を読む。読めなければ実際の現在時刻。 */
export function resolveNow(query: unknown, real: Date = new Date()): Date {
  const v = Array.isArray(query) ? query[0] : query
  return parseJst(v) ?? real
}

export function isPublished(a: Article, now: Date): boolean {
  const t = parseJst(a.published_at)
  return t !== null && t.getTime() <= now.getTime()
}

function time(a: Article): number {
  return parseJst(a.published_at)?.getTime() ?? 0
}

/** 公開済みの記事を、公開日時の新しい順に。 */
export function publishedArticles(list: Article[], now: Date): Article[] {
  return list
    .filter((a) => isPublished(a, now))
    .sort((x, y) => time(y) - time(x) || x.id.localeCompare(y.id))
}

export function pickFeatured(list: Article[], now: Date): Article | undefined {
  return publishedArticles(list, now).find((a) => a.featured)
}

export function findPublished(list: Article[], id: string, now: Date): Article | undefined {
  return list.find((a) => a.id === id && isPublished(a, now))
}

/** 税込価格（消費税 10%、1 円未満切り捨て）。整数のまま計算する。 */
export function priceWithTax(price: number): number {
  return Math.floor((price * 110) / 100)
}

export function formatPrice(price: number): string {
  return `${priceWithTax(price).toLocaleString('en-US')} 円（税込）`
}

export function formatDate(publishedAt: string): string {
  const m = DATETIME.exec(publishedAt)
  if (!m) return ''
  return `${Number(m[1])}年${Number(m[2])}月${Number(m[3])}日`
}

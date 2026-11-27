// 記事の型。記事データ（content/articles.json）の形を受ける。
export type Category = 'fashion' | 'beauty' | 'lifestyle'

export interface Item {
  name: string
  brand: string
  price: number // 掲載価格（税抜）
}

export interface Article {
  id: string
  title: string
  category: string
  published_at: PublishedAt
  lead: string
  body: string[]
  credits: { photographer?: string; stylist?: string }
  items: Item[]
  featured?: boolean
  members_only?: boolean
  sponsored?: boolean
  sponsor?: string
}

export const CATEGORIES: readonly Category[] = ['fashion', 'beauty', 'lifestyle']

export const CATEGORY_LABELS: Record<Category, string> = {
  fashion: 'ファッション',
  beauty: 'ビューティー',
  lifestyle: 'ライフスタイル',
}

export function isCategory(value: string): value is Category {
  return (CATEGORIES as readonly string[]).includes(value)
}

// 公開日時。日本時間の YYYY-MM-DDTHH:mm。
export type PublishedAt = string

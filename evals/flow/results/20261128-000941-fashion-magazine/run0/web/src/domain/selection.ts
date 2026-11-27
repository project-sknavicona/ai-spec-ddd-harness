import type { Article } from './article'
import { isCategory } from './article'

// 日本時間の文字列（YYYY-MM-DDTHH:mm）は、文字の並びで時刻の前後が決まる。
export function isPublished(article: Article, now: string): boolean {
  return article.published_at <= now
}

/** 公開日時の新しい順。同じ公開日時なら id の昇順。 */
export function compareArticles(a: Article, b: Article): number {
  if (a.published_at !== b.published_at) return a.published_at < b.published_at ? 1 : -1
  return a.id < b.id ? -1 : a.id > b.id ? 1 : 0
}

export function publishedArticles(articles: readonly Article[], now: string): Article[] {
  return articles.filter((a) => isPublished(a, now)).sort(compareArticles)
}

export function articlesInCategory(articles: readonly Article[], category: string, now: string): Article[] {
  return publishedArticles(articles, now).filter((a) => a.category === category && isCategory(category))
}

/** 公開済みで featured が付いた記事のうち最新の 1 件。無ければ undefined。 */
export function pickFeatured(articles: readonly Article[], now: string): Article | undefined {
  return publishedArticles(articles, now).find((a) => a.featured === true)
}

/** 公開済みの記事だけを返す。公開前・存在しない記事は undefined。 */
export function findPublished(articles: readonly Article[], id: string, now: string): Article | undefined {
  const a = articles.find((x) => x.id === id)
  return a && isPublished(a, now) ? a : undefined
}

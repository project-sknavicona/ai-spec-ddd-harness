import type { Article } from './article'

/** 読者は全員、会員ではない。会員限定の記事は、本文の最初の 1 段落までしか見せない。 */
export function visibleBody(article: Article): string[] {
  return article.members_only ? article.body.slice(0, 1) : article.body
}

export function needsMembersGate(article: Article): boolean {
  return article.members_only === true
}

export function creditLines(article: Article): string[] {
  const lines: string[] = []
  if (article.credits.photographer) lines.push(`撮影：${article.credits.photographer}`)
  if (article.credits.stylist) lines.push(`スタイリング：${article.credits.stylist}`)
  return lines
}

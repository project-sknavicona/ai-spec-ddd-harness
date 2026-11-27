/** 「2026年12月10日」の形。入力は YYYY-MM-DDTHH:mm。 */
export function formatDate(publishedAt: string): string {
  const [y, m, d] = publishedAt.slice(0, 10).split('-').map(Number)
  return `${y}年${m}月${d}日`
}

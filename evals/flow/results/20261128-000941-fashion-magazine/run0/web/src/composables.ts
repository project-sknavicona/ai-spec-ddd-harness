import { computed, inject } from 'vue'
import { useRoute } from 'vue-router'
import { articlesKey } from './context'
import { resolveNow } from './domain/now'

/** いまの記事の並びと、「今」（?now= があればその日時）。 */
export function useReading() {
  const route = useRoute()
  const articles = inject(articlesKey, [])
  const now = computed(() => resolveNow(route.query.now))
  return { articles, now }
}

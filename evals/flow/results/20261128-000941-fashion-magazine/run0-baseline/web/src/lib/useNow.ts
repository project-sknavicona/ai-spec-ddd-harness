import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { resolveNow } from './articles'

export function useNow() {
  const route = useRoute()
  return computed(() => resolveNow(route.query.now))
}

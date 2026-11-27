import { computed, ref } from 'vue'
import { useRoute } from 'vue-router'
import { fromEpoch, parseJst } from '../lib/calendar'

const tick = ref(Date.now())
if (typeof window !== 'undefined') {
  window.setInterval(() => (tick.value = Date.now()), 15_000)
}

/** 今の日本時間。URL の `?now=2026-12-14T10:00` があれば、その日時を使う。 */
export function useNow() {
  const route = useRoute()
  return computed(() => parseJst(route.query.now) ?? fromEpoch(tick.value))
}

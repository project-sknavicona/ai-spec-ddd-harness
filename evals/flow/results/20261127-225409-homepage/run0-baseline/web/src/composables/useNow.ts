import { computed, ref } from 'vue'
import { useRoute } from 'vue-router'
import { parseNowParam, realNow } from '../lib/jst'

const tick = ref(Date.now())
let timer: ReturnType<typeof setInterval> | undefined

/** 今の日本時間。URL の `?now=` があればそれを使う。 */
export function useNow() {
  if (timer === undefined && typeof window !== 'undefined') {
    timer = setInterval(() => (tick.value = Date.now()), 30_000)
  }
  const route = useRoute()
  return computed(() => parseNowParam(route.query.now) ?? realNow(new Date(tick.value)))
}

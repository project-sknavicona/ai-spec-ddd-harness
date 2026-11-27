import { computed, ref } from 'vue'
import { useRoute } from 'vue-router'
import { parseNow, realJstNow } from './time'

const clock = ref(realJstNow())
if (typeof window !== 'undefined') {
  setInterval(() => (clock.value = realJstNow()), 30_000)
}

/** 画面で使う「今」（日本時間・分まで）。`?now=` があればそちらを使う。 */
export function useNow() {
  const route = useRoute()
  return computed(() => {
    const q = route.query.now
    return parseNow(Array.isArray(q) ? q[0] : q) ?? clock.value
  })
}

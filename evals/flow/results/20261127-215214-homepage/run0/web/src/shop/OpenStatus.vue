<script setup lang="ts">
import { computed } from 'vue'
import type { JstDateTime } from './jst'
import { openStatus } from './calendar'

const props = defineProps<{ now: JstDateTime }>()

const status = computed(() => openStatus(props.now))
const label = computed(
  () => ({ open: '営業中', outside: '営業時間外', closed: '本日休業' })[status.value.kind],
)
const nextText = computed(() => {
  const n = status.value.next
  return n ? `${n.month}月${n.day}日（${n.weekday}）8:00` : ''
})
</script>

<template>
  <section class="open-status" :class="`is-${status.kind}`" data-testid="open-status" aria-live="polite">
    <p class="open-status__label">{{ label }}</p>
    <p v-if="status.next" class="open-status__next">次の営業：{{ nextText }}</p>
  </section>
</template>

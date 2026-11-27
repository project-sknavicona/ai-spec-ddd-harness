<script setup lang="ts">
import { computed } from 'vue'
import type { Jst } from '../domain/jst'
import { formatJa } from '../domain/jst'
import { openStatus, nextOpen } from '../domain/status'
import defaultCalendar from '../../../content/business-calendar.json'
import type { BusinessCalendar } from '../domain/status'

const props = withDefaults(defineProps<{ now: Jst; calendar?: BusinessCalendar }>(), {
  calendar: () => defaultCalendar,
})
const status = computed(() => openStatus(props.now, props.calendar.closedExtra))
const label = computed(() => ({ open: '営業中', closed_hours: '営業時間外', closed_day: '本日休業' })[status.value])
const next = computed(() => (status.value === 'open' ? null : nextOpen(props.now, props.calendar.closedExtra)))
</script>

<template>
  <main class="home">
    <section class="status" :data-status="status">
      <p data-testid="open-status">{{ label }}</p>
      <p v-if="next" class="next">
        次の営業：<span data-testid="open-next" :data-datetime="`${next.date}T${next.time}`">{{ formatJa(next.date, next.time) }}</span>
      </p>
    </section>
    <h1>町のパン屋 こむぎ堂</h1>
  </main>
</template>

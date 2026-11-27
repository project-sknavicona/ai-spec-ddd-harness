<script setup lang="ts">
import { computed } from 'vue'
import { openStatusAt, type OpenStatus } from './openStatus'

// 画面が「今」とみなす日本時間の日時は、画面の共通部分（app）が決めて、渡してくる
const props = defineProps<{ instant: string }>()
const status = computed<OpenStatus>(() => openStatusAt(props.instant))

const labels: Record<OpenStatus, string> = {
  open: '営業中',
  afterHours: '営業時間外',
  closedDay: '本日休業',
}
</script>

<template>
  <main class="home">
    <header class="hero">
      <p class="hero-kicker">町のパン屋</p>
      <h1 class="hero-name">こむぎ堂</h1>
    </header>
    <section class="status-card" :class="`status-${status}`" aria-live="polite" aria-label="今日の店の状態">
      <p class="status-value" data-testid="open-status">{{ labels[status] }}</p>
      <p class="status-hours">営業時間 8:00〜18:00</p>
    </section>
  </main>
</template>

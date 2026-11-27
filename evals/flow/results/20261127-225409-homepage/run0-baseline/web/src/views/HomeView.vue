<script setup lang="ts">
import { computed } from 'vue'
import { useNow } from '../composables/useNow'
import { formatJaDate } from '../lib/jst'
import { formatPrice, productsOn } from '../lib/products'
import { nextBusinessDay, openStatus, SHOP, STATUS_LABEL } from '../lib/shop'

const now = useNow()
const status = computed(() => openStatus(now.value))
const label = computed(() => STATUS_LABEL[status.value])

const detail = computed(() => {
  const open = `${SHOP.openHour}:00`
  const close = `${SHOP.closeHour}:00`
  if (status.value === 'open') return `${close} まで営業しています。`
  if (status.value === 'closed') {
    const next = nextBusinessDay(now.value)
    return `次の営業日は ${formatJaDate(next)} の ${open} からです。`
  }
  if (now.value.hour < SHOP.openHour) return `本日は ${open} から営業します。`
  const next = nextBusinessDay(now.value)
  return `本日の営業は終了しました。次の営業日は ${formatJaDate(next)} の ${open} からです。`
})

const seasonal = computed(() => productsOn(now.value).filter((p) => p.from && p.to))
</script>

<template>
  <section class="hero">
    <p class="eyebrow">町のパン屋</p>
    <h1 class="hero-title">こむぎ堂</h1>
    <p class="lead">毎日、できたてのパンを焼いています。<br />ふらりと立ち寄って、持ち帰りでどうぞ。</p>

    <div class="status-card" :data-status="status">
      <p class="status-caption">今日の店の状態</p>
      <p class="status-label" data-testid="open-status" :data-status="status">{{ label }}</p>
      <p class="status-detail">{{ detail }}</p>
    </div>
  </section>

  <section v-if="seasonal.length" class="card">
    <h2>季節の商品</h2>
    <ul class="plain-list">
      <li v-for="p in seasonal" :key="p.id">
        <span class="name">{{ p.name }}</span>
        <span class="price">{{ formatPrice(p.price) }}</span>
      </li>
    </ul>
  </section>

  <section class="card">
    <h2>こむぎ堂について</h2>
    <p>
      角食パン、クロワッサン、あんぱん、メロンパン。毎日食べても飽きない、素朴であたたかい味を目指しています。
      小さな店ですが、朝いちばんの焼きたてをお届けします。
    </p>
    <div class="actions">
      <RouterLink class="button" to="/products">商品と価格を見る</RouterLink>
      <RouterLink class="button ghost" to="/shop">場所と営業時間</RouterLink>
    </div>
  </section>
</template>

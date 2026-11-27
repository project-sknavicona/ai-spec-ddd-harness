<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import { nowOverride } from '../shell/clock'
import { openStatus } from './domain/business-calendar'
import { toJapanDateTime } from './domain/japan-time'

const route = useRoute()
const status = computed(() => openStatus(toJapanDateTime(nowOverride(route.query) ?? new Date())))
const tone = computed(() => ({ 営業中: 'open', 営業時間外: 'closed', 本日休業: 'off' })[status.value])
const mark = computed(() => ({ 営業中: '●', 営業時間外: '◐', 本日休業: '×' })[status.value])
const note = computed(
  () =>
    ({
      営業中: '18:00 まで営業しています。',
      営業時間外: '営業時間は 8:00〜18:00 です。',
      本日休業: '本日はお休みです。',
    })[status.value],
)
</script>

<template>
  <div class="home">
    <section class="hero">
      <svg class="deco deco-l" viewBox="0 0 60 120" aria-hidden="true"><path d="M30 118 V20" stroke="currentColor" stroke-width="3" fill="none" /><g fill="currentColor"><ellipse cx="22" cy="30" rx="7" ry="12" transform="rotate(-25 22 30)" /><ellipse cx="38" cy="30" rx="7" ry="12" transform="rotate(25 38 30)" /><ellipse cx="22" cy="52" rx="7" ry="12" transform="rotate(-25 22 52)" /><ellipse cx="38" cy="52" rx="7" ry="12" transform="rotate(25 38 52)" /><ellipse cx="22" cy="74" rx="7" ry="12" transform="rotate(-25 22 74)" /><ellipse cx="38" cy="74" rx="7" ry="12" transform="rotate(25 38 74)" /><ellipse cx="30" cy="12" rx="6" ry="11" /></g></svg>
      <svg class="deco deco-r" viewBox="0 0 60 120" aria-hidden="true"><path d="M30 118 V20" stroke="currentColor" stroke-width="3" fill="none" /><g fill="currentColor"><ellipse cx="22" cy="30" rx="7" ry="12" transform="rotate(-25 22 30)" /><ellipse cx="38" cy="30" rx="7" ry="12" transform="rotate(25 38 30)" /><ellipse cx="22" cy="52" rx="7" ry="12" transform="rotate(-25 22 52)" /><ellipse cx="38" cy="52" rx="7" ry="12" transform="rotate(25 38 52)" /><ellipse cx="22" cy="74" rx="7" ry="12" transform="rotate(-25 22 74)" /><ellipse cx="38" cy="74" rx="7" ry="12" transform="rotate(25 38 74)" /><ellipse cx="30" cy="12" rx="6" ry="11" /></g></svg>
      <h1 class="shop-name">こむぎ堂</h1>
      <p class="lead">みなさまのご来店をお待ちしています。</p>
      <div class="today" :class="tone">
        <span class="today-label">今日の営業</span>
        <span class="today-line"><span class="today-mark" aria-hidden="true">{{ mark }}</span><span class="today-status" data-testid="open-status">{{ status }}</span></span>
      </div>
      <p class="today-note">{{ note }}</p>
      <RouterLink class="cta" :to="{ path: '/products', query: route.query }">パンのご案内を見る</RouterLink>
    </section>

    <section class="facts">
      <div class="fact"><h2>営業時間</h2><p>8:00〜18:00</p></div>
      <div class="fact"><h2>お休み</h2><p>毎週火曜日・毎月第 3 水曜日・12 月 31 日〜1 月 3 日</p></div>
      <RouterLink class="fact-link" :to="{ path: '/shop', query: route.query }">店舗案内へ →</RouterLink>
    </section>

    <section class="cards">
      <RouterLink class="card" :to="{ path: '/products', query: route.query }">
        <h2>パンのご案内</h2>
        <p>店頭に並ぶパンと、税込みの値段をご覧いただけます。</p>
        <span class="more">パンの値段を見る →</span>
      </RouterLink>
      <RouterLink class="card" :to="{ path: '/contact', query: route.query }">
        <h2>お問い合わせ</h2>
        <p>ご質問やご相談は、こちらからお送りください。</p>
        <span class="more">お問い合わせへ →</span>
      </RouterLink>
    </section>
  </div>
</template>

<style scoped>
.hero { position: relative; overflow: hidden; padding: 2.25rem 1.25rem 3.5rem; border-radius: 18px; background: linear-gradient(135deg, #f6e3bd, #fbefd6); text-align: center; }
.eyebrow { margin: 0; color: var(--accent); font-weight: 700; letter-spacing: .12em; font-size: .9rem; }
.shop-name { margin: .25rem 0 .5rem; font-family: var(--font-serif); font-size: 2.6rem; color: var(--brown); line-height: 1.3; }
.lead { margin: 0 0 1.5rem; color: var(--ink-soft); }
.deco { position: absolute; bottom: -8px; height: 96px; width: auto; color: #e4c78d; opacity: .7; }
.deco-l { left: 8px; transform: rotate(-8deg); }
.deco-r { right: 8px; transform: rotate(8deg); }
.hero > :not(.deco) { position: relative; }
.today-line { display: inline-flex; align-items: center; gap: .5rem; }
.today-mark { font-size: 1.3rem; }
.today.open .today-mark { color: #3f6b30; }
.today.closed .today-mark { color: var(--accent); }
.today.off .today-mark { color: #8f3a2a; }
.cta { display: inline-block; margin-top: 1.1rem; padding: .7rem 2rem; border-radius: 999px; background: var(--accent); color: #fff; font-weight: 700; text-decoration: none; min-height: 44px; }
.cta:hover { background: #9c5416; }
.facts { display: grid; grid-template-columns: 1fr; gap: .75rem 1.5rem; margin-top: 1.5rem; padding: 1rem 1.2rem; border-radius: 16px; background: var(--card); border: 1px solid var(--line); align-items: start; }
.fact-link { color: var(--accent); font-weight: 700; text-decoration: none; min-height: 44px; display: flex; align-items: center; }
.fact { }
.fact h2 { margin: 0 0 .25rem; font-family: var(--font-serif); font-size: 1.05rem; color: var(--brown); }
.fact p { margin: 0; }
.today { display: inline-flex; flex-direction: column; align-items: center; gap: .1rem; min-width: 14rem; padding: .9rem 1.8rem; border-radius: 16px; background: var(--card); border: 2px solid var(--line); }
.today-label { font-size: .85rem; color: var(--ink-soft); }
.today-status { font-family: var(--font-serif); font-size: 1.8rem; font-weight: 700; color: var(--brown); }
.today.open { border-color: #5c8a4a; background: #f1f7ec; }
.today.open .today-status { color: #3f6b30; }
.today.closed { border-color: var(--accent); background: #fdf2e2; }
.today.closed .today-status { color: var(--accent); }
.today.off { border-color: #a14b3a; background: #fbece8; }
.today.off .today-status { color: #8f3a2a; }
.today-note { margin: 1rem 0 0; font-size: .9rem; color: var(--ink-soft); }
.today-note a { color: var(--accent); font-weight: 700; }
.cards { display: grid; grid-template-columns: 1fr; gap: 1rem; margin-top: 1.5rem; }
.card { display: flex; flex-direction: column; gap: .35rem; padding: 1.2rem; border-radius: 16px; background: var(--card); border: 1px solid var(--line); text-decoration: none; color: var(--ink); box-shadow: 0 2px 0 rgb(90 58 36 / 6%); }
.card:hover { border-color: var(--accent); }
.card h2 { margin: 0; font-family: var(--font-serif); font-size: 1.2rem; color: var(--brown); }
.card p { margin: 0; color: var(--ink-soft); font-size: .95rem; }
.more { margin-top: auto; padding-top: .5rem; color: var(--accent); font-weight: 700; }
@media (min-width: 720px) { .facts { grid-template-columns: 1fr 2fr auto; align-items: center; } .cards { grid-template-columns: repeat(2, 1fr); } .shop-name { font-size: 3.2rem; } }
</style>

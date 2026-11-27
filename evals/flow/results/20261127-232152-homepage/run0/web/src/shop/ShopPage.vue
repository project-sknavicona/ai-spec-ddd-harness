<script setup lang="ts">
import { RouterLink, useRoute } from 'vue-router'
import info from '../../content/shop.json'
import { SHOP } from './domain/business-calendar'

const route = useRoute()
</script>

<template>
  <section class="shop">
    <header class="page-head">
      <p class="eyebrow">こむぎ堂</p>
      <h1>店舗案内</h1>
      <p class="lead">営業時間とお休みの日を、ご案内します。</p>
    </header>

    <div class="panels">
      <section class="panel">
        <h2>営業時間</h2>
        <p class="big" data-testid="shop-hours">{{ SHOP.opensAt }}〜{{ SHOP.closesAt }}</p>
        <p class="small">18:00 閉店です。</p>
      </section>

      <section class="panel">
        <h2>お休みの日（定休日）</h2>
        <ul class="days" data-testid="shop-closed-days">
          <li><span class="kind">毎週</span>火曜日</li>
          <li><span class="kind">毎月</span>第 3 水曜日</li>
          <li><span class="kind">年末年始</span>12 月 31 日〜1 月 3 日</li>
        </ul>
        <p class="small">祝日でも、上のお休みの日以外は営業しています。</p>
      </section>
      <section class="panel wide">
        <h2>場所・ご連絡先</h2>
        <dl class="info">
          <div><dt>住所</dt><dd data-testid="shop-address">{{ info.address }}</dd></div>
          <div><dt>電話</dt><dd data-testid="shop-phone"><a :href="`tel:${info.phone.replace(/-/g, '')}`">{{ info.phone }}</a></dd></div>
        </dl>
        <p class="small">ご質問やご相談は、<RouterLink :to="{ path: '/contact', query: route.query }">お問い合わせ</RouterLink>からもお送りいただけます。</p>
      </section>
    </div>

    <p class="more">今日の営業は、<RouterLink :to="{ path: '/', query: route.query }">ホーム</RouterLink>でご確認いただけます。</p>
  </section>
</template>

<style scoped>
.page-head { margin-bottom: 1.5rem; padding: 1.4rem 1.2rem; border-radius: 16px; background: linear-gradient(135deg, #f6e3bd, #fbefd6); }
.eyebrow { margin: 0 0 .25rem; color: var(--accent); font-weight: 700; letter-spacing: .08em; font-size: .9rem; }
h1 { margin: 0; font-family: var(--font-serif); font-size: 1.8rem; color: var(--brown); }
.panels { display: grid; gap: 1rem; grid-template-columns: 1fr; }
.panel { padding: 1.2rem 1.3rem; border-radius: 16px; background: var(--card); border: 1px solid var(--line); box-shadow: 0 2px 0 rgb(90 58 36 / 6%); }
.wide { grid-column: 1 / -1; }
.panel a { color: var(--accent); font-weight: 700; }
.info { margin: 0; display: grid; gap: .5rem; }
.info div { display: flex; gap: .75rem; align-items: baseline; }
.info dt { flex: 0 0 3.6em; font-size: .85rem; font-weight: 700; color: var(--brown); }
.info dd { margin: 0; font-size: 1.05rem; }
.lead { margin: .5rem 0 0; color: var(--ink-soft); }
.panel h2 { margin: 0 0 .6rem; font-family: var(--font-serif); font-size: 1.2rem; color: var(--brown); }
.big { margin: 0; font-size: 2rem; font-weight: 700; color: var(--accent); font-variant-numeric: tabular-nums; letter-spacing: .02em; }
.small { margin: .6rem 0 0; font-size: .9rem; color: var(--ink-soft); }
.days { list-style: none; margin: 0; padding: 0; display: grid; gap: .5rem; }
.days li { display: flex; align-items: center; gap: .75rem; font-size: 1.05rem; }
.kind { flex: 0 0 auto; width: 5.6em; text-align: center; padding: .1rem .6rem; border-radius: 999px; background: var(--line); color: var(--brown); font-size: .85rem; font-weight: 700; }
.more { margin: 2rem 0 0; text-align: center; color: var(--ink-soft); }
.more a { color: var(--accent); font-weight: 700; }
@media (min-width: 720px) { .panels { grid-template-columns: repeat(2, 1fr); } }
</style>

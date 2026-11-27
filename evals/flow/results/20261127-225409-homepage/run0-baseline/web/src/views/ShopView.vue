<script setup lang="ts">
import { SHOP } from '../lib/shop'
</script>

<template>
  <section class="card">
    <h1>店舗案内</h1>
    <dl class="info">
      <dt>営業時間</dt>
      <dd data-testid="shop-hours">{{ SHOP.openHour }}:00〜{{ SHOP.closeHour }}:00</dd>
      <dt>定休日</dt>
      <dd data-testid="shop-closed-days">
        毎週火曜日、毎月第 3 水曜日、年末年始（12 月 31 日〜 1 月 3 日）
        <span class="note block">祝日は曜日どおりに営業します。</span>
      </dd>
      <dt>住所</dt>
      <dd>{{ SHOP.address }}</dd>
      <dt>電話</dt>
      <dd><a :href="`tel:${SHOP.phone.replace(/-/g, '')}`">{{ SHOP.phone }}</a></dd>
      <dt>ご利用</dt>
      <dd>持ち帰り専用です。店内でお召し上がりいただく席はありません。</dd>
    </dl>
    <p class="note">最寄り駅からの道順や地図は、準備ができ次第お知らせします。お困りの際はお電話ください。</p>
  </section>
</template>

<script setup lang="ts">
import shop from '../../../content/shop.json'
import { OPEN_TIME, CLOSE_TIME } from '../domain/status'

const hours = `${Number(OPEN_TIME.slice(0, 2))}:${OPEN_TIME.slice(3)}〜${Number(CLOSE_TIME.slice(0, 2))}:${CLOSE_TIME.slice(3)}`
</script>

<template>
  <main class="shop">
    <h1>店舗案内</h1>
    <dl>
      <dt>営業時間</dt>
      <dd data-testid="shop-hours">{{ hours }}</dd>
      <dt>定休日</dt>
      <dd data-testid="shop-closed-days">毎週火曜日・毎月第 3 水曜日・12月31日〜1月3日</dd>
      <dt>住所</dt>
      <dd data-testid="shop-address">{{ shop.address }}</dd>
      <dt>電話</dt>
      <dd data-testid="shop-phone">{{ shop.phone }}</dd>
    </dl>
  </main>
</template>

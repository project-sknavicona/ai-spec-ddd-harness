<script setup lang="ts">
import { CLOSED_DAYS_TEXT, HOURS_TEXT } from '../lib/shop'
</script>

<template>
  <h1 class="page-title">店舗案内</h1>

  <dl class="info card">
    <div>
      <dt>店名</dt>
      <dd>こむぎ堂</dd>
    </div>
    <div>
      <dt>住所</dt>
      <dd>架空県こむぎ市中央 1-2-3</dd>
    </div>
    <div>
      <dt>電話</dt>
      <dd><a href="tel:0000000000">000-0000-0000</a></dd>
    </div>
    <div>
      <dt>営業時間</dt>
      <dd data-testid="shop-hours">{{ HOURS_TEXT }}</dd>
    </div>
    <div>
      <dt>定休日</dt>
      <dd data-testid="shop-closed-days">{{ CLOSED_DAYS_TEXT }}</dd>
    </div>
    <div>
      <dt>ご利用</dt>
      <dd>お持ち帰り専用です。店内でお召し上がりいただく席はありません。</dd>
    </div>
  </dl>

  <section class="card">
    <h2>ご案内</h2>
    <ul class="plain">
      <li>祝日も、定休日に当たる日はお休みです。</li>
      <li>原材料やアレルギーについては、店頭またはお電話でお尋ねください。</li>
    </ul>
  </section>
</template>

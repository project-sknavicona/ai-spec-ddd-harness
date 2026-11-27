<script setup lang="ts">
import { BusinessHours, ShopContact } from './shop'

// 店の案内は日時に左右されない（今の日時は、トップの「今日の状態」だけが使う）
defineProps<{ instant: string }>()

const contact = new ShopContact()
const hours = new BusinessHours()
const hm = (minute: number) => `${Math.floor(minute / 60)}:${String(minute % 60).padStart(2, '0')}`
</script>

<template>
  <main class="shop">
    <h1 class="page-title">店舗案内</h1>

    <section class="info-card">
      <h2>営業時間</h2>
      <p class="info-main" data-testid="shop-hours">{{ hm(hours.openMinute) }}〜{{ hm(hours.closeMinute) }}（{{ hm(hours.closeMinute) }} に閉店）</p>
    </section>

    <section class="info-card">
      <h2>定休日</h2>
      <ul class="info-list" data-testid="shop-closed-days">
        <li>毎週火曜日</li>
        <li>毎月第 3 水曜日（15〜21 日の水曜日）</li>
        <li>年末年始の休み：12月31日〜1月3日</li>
      </ul>
      <p class="info-note">祝日は関係なく、曜日と日付で決めています。</p>
    </section>

    <section class="info-card">
      <h2>場所とご連絡</h2>
      <p class="info-main" data-testid="shop-address">{{ contact.address }}</p>
      <p class="info-main">
        電話 <a class="tel" :href="`tel:${contact.phone.replaceAll('-', '')}`" data-testid="shop-tel">{{ contact.phone }}</a>
      </p>
    </section>
  </main>
</template>

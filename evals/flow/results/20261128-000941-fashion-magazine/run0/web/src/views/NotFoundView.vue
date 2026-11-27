<script setup lang="ts">
import { RouterLink } from 'vue-router'
</script>

<template>
  <section class="notice" data-testid="not-found">
    <h1>見つかりません</h1>
    <p>お探しのページは、見つかりませんでした。</p>
    <p><RouterLink to="/">トップへ戻る</RouterLink></p>
  </section>
</template>

<script setup lang="ts">
withDefaults(defineProps<{ message?: string }>(), {
  message: 'お探しのページは見つかりませんでした。',
})
</script>

<template>
  <section class="not-found" data-testid="not-found">
    <h1 class="section-title">見つかりません</h1>
    <p>{{ message }}</p>
    <RouterLink to="/">トップへ戻る</RouterLink>
  </section>
</template>

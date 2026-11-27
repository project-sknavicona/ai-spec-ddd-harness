<script setup lang="ts">
import { errorMessage } from './error'
</script>

<template>
  <div class="page">
    <header class="page-header">
      <h1 class="site-title">読書記録</h1>
      <nav class="nav">
        <RouterLink to="/" data-testid="nav-books">本の一覧</RouterLink>
        <RouterLink to="/stats" data-testid="nav-stats">年ごとの集計</RouterLink>
      </nav>
    </header>
    <main class="page-main">
      <p v-if="errorMessage" class="error-message" role="alert" data-testid="error-message">{{ errorMessage }}</p>
      <RouterView />
    </main>
  </div>
</template>

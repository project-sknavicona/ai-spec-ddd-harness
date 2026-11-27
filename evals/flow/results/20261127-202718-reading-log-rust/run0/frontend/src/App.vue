<script setup lang="ts">
import { errorMessage } from './state'
</script>

<template>
  <div class="page">
    <header class="header">
      <h2 class="brand">読書記録</h2>
      <nav class="nav">
        <router-link to="/" data-testid="nav-books">本の一覧</router-link>
        <router-link to="/stats" data-testid="nav-stats">年ごとの集計</router-link>
      </nav>
    </header>
    <p v-if="errorMessage" class="error" role="alert" data-testid="error-message">{{ errorMessage }}</p>
    <main><router-view /></main>
  </div>
</template>

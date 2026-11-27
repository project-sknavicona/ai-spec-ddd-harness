<script setup lang="ts">
import { errorMessage } from './api'
</script>

<template>
  <div class="app">
    <header class="app-header">
      <span class="app-title">読書履歴</span>
      <nav class="app-nav">
        <router-link to="/" data-testid="nav-books">本の一覧</router-link>
        <router-link to="/stats" data-testid="nav-stats">年ごとの集計</router-link>
      </nav>
    </header>
    <main class="app-main">
      <p v-if="errorMessage" class="error" role="alert" data-testid="error-message">{{ errorMessage }}</p>
      <router-view />
    </main>
  </div>
</template>

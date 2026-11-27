<template>
  <main class="page">
    <header class="page-header">
      <h1>読書記録</h1>
      <nav class="nav" aria-label="メニュー">
        <router-link to="/" data-testid="nav-books">本の一覧</router-link>
        <router-link to="/stats" data-testid="nav-stats">年ごとの集計</router-link>
      </nav>
    </header>
    <router-view />
  </main>
</template>

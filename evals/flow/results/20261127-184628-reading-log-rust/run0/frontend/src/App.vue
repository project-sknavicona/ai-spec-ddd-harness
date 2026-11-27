<template>
  <header>
    <h1>読書履歴</h1>
    <nav>
      <router-link to="/" data-testid="nav-books">本の一覧</router-link>
      <router-link to="/stats" data-testid="nav-stats">年ごとの集計</router-link>
    </nav>
  </header>
  <main>
    <router-view />
  </main>
</template>

<style>
body { font-family: sans-serif; margin: 0 auto; max-width: 48rem; padding: 1rem; }
nav a { margin-right: 1rem; }
.error { color: #b00020; }
li { margin: 0.25rem 0; }
</style>

<template>
  <header>
    <nav>
      <RouterLink to="/">本の一覧</RouterLink>
      <RouterLink to="/stats">年ごとの集計</RouterLink>
    </nav>
  </header>
  <main>
    <RouterView />
  </main>
</template>

import { createRouter, createWebHistory, type RouterHistory } from 'vue-router'
import BookListView from './views/BookListView.vue'
import BookDetailView from './views/BookDetailView.vue'
import StatsView from './views/StatsView.vue'
import { clearError } from './error'

export function makeRouter(history: RouterHistory = createWebHistory()) {
  const router = createRouter({
    history,
    routes: [
      { path: '/', component: BookListView },
      { path: '/books/:id', component: BookDetailView },
      { path: '/stats', component: StatsView },
    ],
  })
  router.afterEach(() => clearError())
  return router
}

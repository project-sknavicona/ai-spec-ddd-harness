import { createRouter, createWebHistory, type RouterHistory } from 'vue-router'
import BooksView from './views/BooksView.vue'
import BookDetailView from './views/BookDetailView.vue'
import StatsView from './views/StatsView.vue'

export function createAppRouter(history: RouterHistory = createWebHistory()) {
  return createRouter({
    history,
    routes: [
      { path: '/', component: BooksView },
      { path: '/books/:id(\\d+)', component: BookDetailView, props: true },
      { path: '/stats', component: StatsView },
    ],
  })
}

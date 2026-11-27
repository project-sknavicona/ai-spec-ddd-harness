import { createRouter, createWebHistory, type RouterHistory } from 'vue-router'
import BooksView from './views/BooksView.vue'
import BookView from './views/BookView.vue'
import StatsView from './views/StatsView.vue'

export function makeRouter(history: RouterHistory = createWebHistory()) {
  return createRouter({
    history,
    routes: [
      { path: '/', component: BooksView },
      { path: '/books/:id', component: BookView },
      { path: '/stats', component: StatsView },
    ],
  })
}

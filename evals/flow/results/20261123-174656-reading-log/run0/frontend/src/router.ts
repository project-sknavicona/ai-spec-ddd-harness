import type { RouteRecordRaw } from 'vue-router'
import BookListView from './views/BookListView.vue'
import BookDetailView from './views/BookDetailView.vue'
import StatsView from './views/StatsView.vue'

export const routes: RouteRecordRaw[] = [
  { path: '/', component: BookListView },
  { path: '/books/:id', component: BookDetailView },
  { path: '/stats', component: StatsView },
]

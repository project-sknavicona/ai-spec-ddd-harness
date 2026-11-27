import { createRouter, type RouteRecordRaw, type RouterHistory } from 'vue-router'
import { clearError } from './state'
import BooksView from './views/BooksView.vue'
import BookDetailView from './views/BookDetailView.vue'
import StatsView from './views/StatsView.vue'

export const routes: RouteRecordRaw[] = [
  { path: '/', component: BooksView },
  { path: '/books/:id(\\d+)', component: BookDetailView },
  { path: '/stats', component: StatsView },
]

/** 画面の組み立て。移るたびに、前の誤りの知らせを消す。 */
export function createAppRouter(history: RouterHistory) {
  const router = createRouter({ history, routes })
  router.afterEach(() => clearError())
  return router
}

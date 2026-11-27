import { createRouter, type RouterHistory } from 'vue-router'
import BookListView from './views/BookListView.vue'
import BookDetailView from './views/BookDetailView.vue'
import StatsView from './views/StatsView.vue'
import { errorMessage } from './api'

export function makeRouter(history: RouterHistory) {
  const router = createRouter({
    history,
    routes: [
      { path: '/', component: BookListView },
      { path: '/books/:id', component: BookDetailView },
      { path: '/stats', component: StatsView },
    ],
  })
  // 画面を移ったら、前の画面の知らせは消す。
  router.beforeEach(() => {
    errorMessage.value = ''
  })
  return router
}

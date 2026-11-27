import { createRouter, type RouterHistory } from 'vue-router'
import { carriedNow } from './domain/now'
import HomeView from './views/HomeView.vue'
import CategoryView from './views/CategoryView.vue'
import ArticleView from './views/ArticleView.vue'
import NotFoundView from './views/NotFoundView.vue'

export function createAppRouter(history: RouterHistory) {
  const router = createRouter({
    history,
    routes: [
      { path: '/', component: HomeView },
      { path: '/category/:category', component: CategoryView },
      { path: '/articles/:id', component: ArticleView },
      { path: '/:rest(.*)*', component: NotFoundView },
    ],
    scrollBehavior: () => ({ top: 0 }),
  })

  // 画面を移っても、?now= の日時を引き継ぐ。
  router.beforeEach((to, from) => {
    const now = carriedNow(from.query.now)
    if (now && to.query.now === undefined) {
      return { path: to.path, query: { ...to.query, now }, hash: to.hash }
    }
    return true
  })
  return router
}

import { createRouter, createWebHistory } from 'vue-router'
import HomeView from './views/HomeView.vue'
import CategoryView from './views/CategoryView.vue'
import ArticleView from './views/ArticleView.vue'
import NotFoundView from './views/NotFoundView.vue'

export const routes = [
  { path: '/', component: HomeView },
  { path: '/category/:category', component: CategoryView },
  { path: '/articles/:id', component: ArticleView },
  { path: '/:rest(.*)*', component: NotFoundView },
]

/** 画面を移っても ?now= を引き継ぐ。 */
export function keepNow(router: ReturnType<typeof createRouter>) {
  router.beforeEach((to, from) => {
    if (from.query.now !== undefined && to.query.now === undefined) {
      return { path: to.path, query: { ...to.query, now: from.query.now }, hash: to.hash }
    }
  })
}

export function createAppRouter(history = createWebHistory()) {
  const router = createRouter({
    history,
    routes,
    scrollBehavior: () => ({ top: 0 }),
  })
  keepNow(router)
  return router
}

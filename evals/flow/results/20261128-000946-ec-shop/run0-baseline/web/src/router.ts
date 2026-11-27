import { createRouter, createWebHistory, type RouterHistory } from 'vue-router'
import ProductList from './views/ProductList.vue'
import ProductDetail from './views/ProductDetail.vue'
import CartView from './views/CartView.vue'
import CheckoutView from './views/CheckoutView.vue'
import { clearError } from './lib/notice'

export function createAppRouter(history: RouterHistory = createWebHistory()) {
  const router = createRouter({
    history,
    routes: [
      { path: '/', component: ProductList },
      { path: '/products/:id', component: ProductDetail, props: true },
      { path: '/cart', component: CartView },
      { path: '/checkout', component: CheckoutView },
      { path: '/:rest(.*)*', component: ProductList },
    ],
    scrollBehavior: () => ({ top: 0 }),
  })

  // 画面を移っても、?now= を引き継ぐ
  router.beforeEach((to, from) => {
    if (from.query.now !== undefined && to.query.now === undefined) {
      return { ...to, query: { ...to.query, now: from.query.now }, replace: true }
    }
  })
  // 知らせは、画面を移ったら消す
  router.afterEach((to, from) => {
    if (to.path !== from.path) clearError()
  })
  return router
}

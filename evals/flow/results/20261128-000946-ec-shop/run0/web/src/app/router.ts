import { createRouter, createWebHistory, createMemoryHistory, type RouterHistory } from 'vue-router'
import ProductList from '../catalog/ui/ProductList.vue'
import ProductPage from './ProductPage.vue'
import CartView from '../cart/ui/CartView.vue'
import CheckoutView from '../order/ui/CheckoutView.vue'

export function buildRouter(history: RouterHistory = createWebHistory()) {
  const router = createRouter({
    history,
    routes: [
      { path: '/', component: ProductList },
      { path: '/products/:id', component: ProductPage, props: true },
      { path: '/cart', component: CartView },
      { path: '/checkout', component: CheckoutView },
    ],
  })
  // 画面を移っても、URL の now（確認用の日時の差し替え）を引き継ぐ。
  router.beforeEach((to, from) => {
    if (from.query.now && !to.query.now) {
      return { path: to.path, query: { ...to.query, now: from.query.now }, hash: to.hash }
    }
  })
  return router
}

export function buildMemoryRouter() {
  return buildRouter(createMemoryHistory())
}

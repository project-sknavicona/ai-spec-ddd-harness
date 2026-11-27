import { createRouter, createWebHistory, type RouterHistory } from 'vue-router'
import HomeView from '../shop/HomeView.vue'
import ProductsView from '../catalog/ProductsView.vue'
import ShopView from '../shop/ShopView.vue'
import ContactView from '../inquiry/ContactView.vue'

export function createAppRouter(history: RouterHistory = createWebHistory()) {
  const router = createRouter({
    history,
    routes: [
      { path: '/', component: HomeView },
      { path: '/products', component: ProductsView },
      { path: '/shop', component: ShopView },
      { path: '/contact', component: ContactView },
    ],
  })
  // 画面を移っても、URL の now（確認のための日時）を引き継ぐ
  router.beforeEach((to, from) => {
    if (from.query.now !== undefined && to.query.now === undefined) {
      return { path: to.path, query: { ...to.query, now: from.query.now }, hash: to.hash }
    }
  })
  return router
}

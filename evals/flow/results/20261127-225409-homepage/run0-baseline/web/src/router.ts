import { createRouter, createWebHistory } from 'vue-router'
import HomeView from './views/HomeView.vue'
import ProductsView from './views/ProductsView.vue'
import ShopView from './views/ShopView.vue'
import ContactView from './views/ContactView.vue'

export const routes = [
  { path: '/', component: HomeView, meta: { title: 'こむぎ堂｜町のパン屋' } },
  { path: '/products', component: ProductsView, meta: { title: '商品と価格｜こむぎ堂' } },
  { path: '/shop', component: ShopView, meta: { title: '店舗案内｜こむぎ堂' } },
  { path: '/contact', component: ContactView, meta: { title: 'お問い合わせ｜こむぎ堂' } },
]

export function createAppRouter(history = createWebHistory()) {
  const router = createRouter({
    history,
    routes,
    scrollBehavior: () => ({ top: 0 }),
  })

  // 画面を移っても ?now= を引き継ぐ
  router.beforeEach((to, from) => {
    const now = from.query.now
    if (now !== undefined && to.query.now === undefined) {
      return { path: to.path, query: { ...to.query, now }, hash: to.hash }
    }
  })
  router.afterEach((to) => {
    if (typeof to.meta.title === 'string') document.title = to.meta.title
  })
  return router
}

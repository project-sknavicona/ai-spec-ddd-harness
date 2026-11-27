import { createRouter, createWebHistory } from 'vue-router'
import HomeView from './views/HomeView.vue'
import ProductsView from './views/ProductsView.vue'
import ShopView from './views/ShopView.vue'
import ContactView from './views/ContactView.vue'

export const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', name: 'home', component: HomeView, meta: { title: 'こむぎ堂｜町のパン屋' } },
    { path: '/products', name: 'products', component: ProductsView, meta: { title: '商品と価格｜こむぎ堂' } },
    { path: '/shop', name: 'shop', component: ShopView, meta: { title: '店舗案内｜こむぎ堂' } },
    { path: '/contact', name: 'contact', component: ContactView, meta: { title: 'お問い合わせ｜こむぎ堂' } },
    { path: '/:rest(.*)*', redirect: '/' },
  ],
  scrollBehavior: () => ({ top: 0 }),
})

// 画面を移っても、URL の ?now=... を引き継ぐ
router.beforeEach((to, from) => {
  if (to.query.now === undefined && from.query.now !== undefined) {
    return { path: to.path, query: { ...to.query, now: from.query.now }, hash: to.hash }
  }
})

router.afterEach((to) => {
  if (typeof to.meta.title === 'string') document.title = to.meta.title
})

import { createRouter, type RouterHistory } from 'vue-router'
import HomePage from '../storefront/ui/HomePage.vue'
import ProductsPage from '../storefront/ui/ProductsPage.vue'
import ShopPage from '../storefront/ui/ShopPage.vue'
import ContactPage from '../inquiry/ui/ContactPage.vue'
import NotFoundPage from './NotFoundPage.vue'

// 画面の場所：トップ /、商品 /products、店舗案内 /shop、お問い合わせ /contact
export function createAppRouter(history: RouterHistory) {
  return createRouter({
    history,
    routes: [
      { path: '/', component: HomePage },
      { path: '/products', component: ProductsPage },
      { path: '/shop', component: ShopPage },
      { path: '/contact', component: ContactPage },
      { path: '/:pathMatch(.*)*', component: NotFoundPage },
    ],
  })
}

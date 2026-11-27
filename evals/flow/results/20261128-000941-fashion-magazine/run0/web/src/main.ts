import { createApp } from 'vue'
import { createWebHistory } from 'vue-router'
import App from './App.vue'
import { articles } from './data'
import { createAppRouter } from './router'
import './style.css'

const router = createAppRouter(createWebHistory())
createApp(App, { articles }).use(router).mount('#app')

import { createApp } from 'vue'
import App from './app/App.vue'
import { makeRouter } from './app/router'
import { appRoutes } from './routes'
import './app/style.css'

createApp(App).use(makeRouter(appRoutes())).mount('#app')

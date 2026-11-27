import { createApp } from 'vue'
import App from './App.vue'
import { createAppRouter } from './shell/router'
import './shell/styles.css'

createApp(App).use(createAppRouter()).mount('#app')

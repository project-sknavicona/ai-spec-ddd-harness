import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'

// 開発のときは、/api をバックエンド（既定では 8080 番）へ中継する。
export default defineConfig({
  plugins: [vue()],
  server: { proxy: { '/api': 'http://localhost:8080' } },
  test: { environment: 'jsdom' },
})

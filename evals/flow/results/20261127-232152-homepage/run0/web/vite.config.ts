/// <reference types="vitest/config" />
import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// テストは、端末の時差が UTC のときの動きも確かめる（日本時間で判定できているか）
process.env.TZ = 'UTC'

export default defineConfig({
  plugins: [vue()],
  server: { port: 5173, strictPort: true },
  test: { environment: 'jsdom', include: ['tests/**/*.test.ts'] },
})

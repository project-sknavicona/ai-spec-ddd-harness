import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'

// 実際のブラウザ（Chromium）で、スマートフォンの幅（360px）の見え方を確かめる
export default defineConfig({
  plugins: [vue()],
  test: {
    include: ['src/**/*.browser.test.ts'],
    browser: {
      enabled: true,
      provider: 'playwright',
      headless: true,
      name: 'chromium',
      viewport: { width: 360, height: 640 },
    },
  },
})

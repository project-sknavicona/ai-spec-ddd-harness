import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'

export default defineConfig({
  plugins: [vue()],
  server: { port: 5173 },
  test: { globalSetup: ['./vitest.global-setup.ts'], environment: 'jsdom', include: ['src/**/*.test.ts'], exclude: ['src/**/*.browser.test.ts', 'node_modules/**'] },
})

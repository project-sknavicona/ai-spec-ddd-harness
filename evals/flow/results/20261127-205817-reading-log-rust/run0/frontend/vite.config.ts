import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'

export default defineConfig({
  plugins: [vue()],
  server: {
    proxy: {
      '/api': {
        target: 'http://127.0.0.1:8080',
        // バックエンドに届かないときは、503 で返す（画面は「サーバーに接続できません」と出す）。
        configure: (proxy) => {
          proxy.on('error', (_err, _req, res) => {
            if ('writeHead' in res && !res.headersSent) {
              res.writeHead(503, { 'Content-Type': 'application/json' })
              res.end('{"error":"サーバーに接続できません"}')
            }
          })
        },
      },
    },
  },
  test: { environment: 'jsdom', globals: false, testTimeout: 60000 },
})

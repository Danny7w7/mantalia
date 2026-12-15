import { fileURLToPath, URL } from 'node:url'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  // El servidor publica la app en /panel/; lo demás (API, entrada, informes) es suyo.
  base: '/panel/',
  // La política de contenido del servidor no admite fuentes incrustadas en el CSS.
  build: { assetsInlineLimit: 0 },
  server: {
    proxy: {
      '^/(?!panel(/|$))': {
        target: process.env.MANTALIA_SERVER ?? 'http://127.0.0.1:3000',
        // El servidor compara el origen con el host: si no coinciden, rechaza el envío.
        changeOrigin: false,
      },
    },
  },
  plugins: [react()],
  resolve: {
    alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) },
  },
  test: { environment: 'node' },
})

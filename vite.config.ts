import process from 'node:process';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

const host = process.env.TAURI_DEV_HOST;

// Configuración recomendada por Tauri: https://v2.tauri.app/start/frontend/vite/
export default defineConfig({
  plugins: [react()],
  // No ocultar los errores de Rust en la terminal.
  clearScreen: false,
  server: {
    // Tauri espera un puerto fijo: falla si está ocupado.
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: 'ws', host, port: 1421 } : undefined,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
  build: {
    // WebView2 en Windows (Chromium) y WKWebView en macOS.
    target: process.env.TAURI_ENV_PLATFORM === 'windows' ? 'chrome105' : 'safari13',
    sourcemap: Boolean(process.env.TAURI_ENV_DEBUG),
  },
});

import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

// The address of the PC on the local network, when the app runs on a real Android device.
const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  root: 'ui',
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: 'ws', host, port: 1421 } : undefined,
    fs: { allow: ['..'] },
  },
  // WebView2 updates itself; on Android the oldest WebView in use is the one of the `oklch` colours.
  build: { target: ['chrome111'], outDir: 'dist', emptyOutDir: true, assetsInlineLimit: 0, chunkSizeWarningLimit: 1500 },
  test: { include: ['src/**/*.test.ts'] },
});

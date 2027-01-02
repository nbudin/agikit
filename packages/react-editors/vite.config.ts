import { resolve } from 'path';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import wasm from 'vite-plugin-wasm';
import topLevelAwait from 'vite-plugin-top-level-await';

export default defineConfig({
  root: 'dev-site',
  plugins: [react(), wasm(), topLevelAwait()],
  resolve: {
    alias: {
      // @agikit/napi imports its browser wasm build from the published package, which doesn't
      // exist in this repository
      '@agikit/napi-wasm32-wasip1': resolve(__dirname, '../agikit-napi/agikit.wasip1-browser.js'),
    },
  },
  optimizeDeps: {
    exclude: ['@agikit/core', '@agikit/napi', '@agikit/napi-wasm32-wasip1'],
  },
  build: {
    rollupOptions: {
      input: {
        index: resolve(__dirname, 'dev-site/index.html'),
        'pic-editor': resolve(__dirname, 'dev-site/pic-editor.html'),
        'view-editor': resolve(__dirname, 'dev-site/view-editor.html'),
        'sound-editor': resolve(__dirname, 'dev-site/sound-editor.html'),
      },
    },
  },
});

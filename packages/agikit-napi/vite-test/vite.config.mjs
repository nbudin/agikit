// Builds a small page that uses the wasm build the way a browser app would:
// `yarn build:wasm && yarn test:vite`, then `yarn vite preview vite-test` and open the page.
import { fileURLToPath } from 'url';

export default {
  resolve: {
    alias: {
      // browser.js imports the wasm build from its published package, which doesn't exist here
      '@agikit/napi-wasm32-wasip1': fileURLToPath(new URL('../agikit.wasip1-browser.js', import.meta.url)),
    },
  },
  // the loader uses top-level await
  build: { target: 'esnext' },
  optimizeDeps: { exclude: ['@agikit/napi-wasm32-wasip1'], esbuildOptions: { target: 'esnext' } },
};

import { defineConfig } from 'vitest/config';

export default defineConfig({
  // The shared locale files live at the repository root (`/locales`), outside this package.
  server: { fs: { allow: ['..'] } },
  // The lazily loaded Three.js orbit view is its own chunk (about 520 kB); the main bundle stays small.
  build: { target: 'es2022', sourcemap: true, chunkSizeWarningLimit: 600 },
  test: { environment: 'node', include: ['src/**/*.test.ts'] },
});

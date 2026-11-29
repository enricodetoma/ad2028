import { defineConfig } from 'vitest/config';

export default defineConfig({
  // The shared locale files live at the repository root (`/locales`), outside this package.
  server: { fs: { allow: ['..'] } },
  build: { target: 'es2022', sourcemap: true },
  test: { environment: 'node', include: ['src/**/*.test.ts'] },
});

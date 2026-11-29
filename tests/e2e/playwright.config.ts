import { defineConfig } from '@playwright/test';

// Serves the production build of web/ (run `npm run build` there first; CI does).
// Set PW_CHROMIUM to a Chromium binary to use it instead of Playwright's own download.
const executablePath = process.env['PW_CHROMIUM'];

export default defineConfig({
  testDir: '.',
  testMatch: '*.spec.ts',
  timeout: 60_000,
  fullyParallel: true,
  retries: 0,
  reporter: [['list']],
  use: {
    baseURL: 'http://localhost:4173',
    trace: 'off',
    viewport: { width: 1400, height: 900 },
    launchOptions: executablePath ? { executablePath } : {},
  },
  webServer: [
    {
      command: 'npm --prefix ../../web run preview -- --port 4173 --strictPort',
      url: 'http://localhost:4173',
      reuseExistingServer: true,
      timeout: 30_000,
    },
    {
      // The real relay (Worker + Durable Objects on workerd); ALLOW_LOCALHOST comes from .dev.vars.
      command: 'npm --prefix ../../server run dev -- --port 8787 --local',
      url: 'http://localhost:8787/api/health',
      reuseExistingServer: true,
      timeout: 60_000,
    },
  ],
});

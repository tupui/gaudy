// The page end to end in headless Chromium, on testnet, with a stub wallet
// (helpers.ts). One worker: the sales share one wallet and run in order.
//
//   make e2e      (or: cd web/e2e && bun install && bunx playwright test)

import { defineConfig, devices } from '@playwright/test';

// dev.ts's port; E2E_PORT picks another when 8644 serves something else.
const port = process.env.E2E_PORT ?? '8644';
const url = `http://localhost:${port}/`;

export default defineConfig({
  testDir: '.',
  workers: 1,
  retries: 0,
  timeout: 60_000,
  reporter: 'list',
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
  use: {
    baseURL: url,
    headless: true,
  },
  webServer: { command: 'bun ../dev.ts', url, reuseExistingServer: true, env: { PORT: port } },
});

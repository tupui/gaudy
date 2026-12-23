// The built site end to end in headless Chromium, under its CSP, on testnet,
// with a stub wallet (helpers.ts). One worker: the sales share one wallet and
// run in order. The headless shell has no GPU; gpu.spec.ts runs in the full
// browser, which does.
//
//   make e2e      (builds the site, then: cd web/e2e && bunx playwright test)
//   make campaign-e2e (the site with its campaign, on the deployed campaign server)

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
  projects: [
    { name: 'chromium', testIgnore: /gpu\.spec/, use: { ...devices['Desktop Chrome'] } },
    {
      name: 'gpu',
      testMatch: /gpu\.spec/,
      use: { ...devices['Desktop Chrome'], channel: 'chromium', launchOptions: { args: ['--enable-unsafe-webgpu', '--enable-gpu'], ignoreDefaultArgs: ['--disable-popup-blocking'] } },
    },
  ],
  use: {
    baseURL: url,
    headless: true,
    // It would answer before the tests' own routes.
    serviceWorkers: 'block',
    // Playwright turns it off; the wallet's window must get past it (helpers.ts, stubKit).
    launchOptions: { ignoreDefaultArgs: ['--disable-popup-blocking'] },
  },
  webServer: { command: 'bun ../dev.ts out', url, reuseExistingServer: true, env: { PORT: port } },
});

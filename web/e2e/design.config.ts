// Pictures of the page's screens for the design canvas (AGENTS.md, Design).
//
//   make design      (builds the site, then: cd web/e2e && bunx playwright test -c design.config.ts)

import { defineConfig } from '@playwright/test';

import base from './playwright.config';

export default defineConfig({ ...base, testDir: './design', testMatch: /capture\.ts/, timeout: 300_000, projects: [{ name: 'design', use: { ...base.projects![0]!.use, actionTimeout: 30_000 } }] });

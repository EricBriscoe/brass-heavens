import { defineConfig } from '@playwright/test';
import { existsSync, readFileSync } from 'node:fs';

// PW_BASE_URL=https://… runs the same tests against a deployed copy. Without it the tests build the
// site and start the Worker with a local database (`wrangler dev` builds the Rust Worker itself).
const remote = process.env.PW_BASE_URL;

// The admin tests sign in with the local Worker's token, kept in the gitignored .dev.vars.
if (!remote && !process.env.ADMIN_TOKEN && existsSync('.dev.vars')) {
  const m = /^ADMIN_TOKEN=(.*)$/m.exec(readFileSync('.dev.vars', 'utf8'));
  if (m) process.env.ADMIN_TOKEN = m[1].trim();
}

export default defineConfig({
  testDir: 'tests/e2e',
  timeout: 60_000,
  // Every test starts from its own fresh browser context, so tests in one file run side by side too.
  fullyParallel: true,
  // GitHub's runners have four cores.
  workers: process.env.CI ? 4 : undefined,
  use: { baseURL: remote ?? 'http://localhost:8790', headless: true, viewport: { width: 1400, height: 900 } },
  projects: [
    { name: 'chrome', use: { channel: 'chrome' } },
    // Safari's engine, for the tests tagged @webkit: behaviour that differs there (focus on click).
    { name: 'webkit', use: { browserName: 'webkit' }, grep: /@webkit/ },
  ],
  webServer: remote
    ? undefined
    : {
        command:
          'npm run build && npx wrangler d1 migrations apply brass-heavens-playtest --local && npx wrangler dev --port 8790',
        port: 8790,
        reuseExistingServer: false,
        timeout: 900_000,
      },
});

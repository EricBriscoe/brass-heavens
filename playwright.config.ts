import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: 'tests/e2e',
  timeout: 60_000,
  use: { baseURL: 'http://localhost:4317', channel: 'chrome', headless: true, viewport: { width: 1400, height: 900 } },
  webServer: { command: 'npm run build && npx vite preview --port 4317 --strictPort', port: 4317, reuseExistingServer: false, timeout: 120_000 },
});

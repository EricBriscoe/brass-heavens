import { test, expect } from '@playwright/test';

test('a failure inside the game stops it plainly: the player is told to reload, and the error reaches the playtest', async ({ page }) => {
  const sent: string[] = [];
  await page.route('**/api/ingest', (r) => {
    sent.push(r.request().postData() ?? '');
    return r.fulfill({ status: 200, contentType: 'application/json', body: '{"ok":true}' });
  });
  await page.goto('/');
  await page.getByRole('button', { name: 'That’s fine' }).click();
  const crank = page.getByRole('button', { name: 'Turn the crank' });
  for (let i = 0; i < 3; i++) await crank.click();
  await page.evaluate(() => {
    // The tab is hidden for a moment: the game saves, at 3 Lumen.
    for (const hidden of [true, false]) {
      Object.defineProperty(document, 'hidden', { value: hidden, configurable: true });
      document.dispatchEvent(new Event('visibilitychange'));
    }
  });
  // A browser call made in the middle of a game step throws once (stands in for any panic there).
  await page.evaluate(() => {
    const real = Date.now;
    let once = true;
    Date.now = () => {
      if (once) {
        once = false;
        throw new Error('transient failure');
      }
      return real();
    };
  });
  const alert = page.getByRole('alert').filter({ hasText: 'The orrery stopped' });
  await expect(alert).toBeVisible({ timeout: 5_000 });
  await alert.getByRole('button', { name: 'Reload' }).click();
  await expect(crank).toBeVisible();
  await expect(page.getByLabel('Lumen', { exact: true })).toHaveText('3'); // the last save
  await expect
    .poll(() => sent.some((b) => b.includes('"k":"err"') && b.includes('transient failure')), { timeout: 30_000 })
    .toBe(true);
});

test('after a failure the stopped game stays stopped: Escape keeps the notice, and the page goes quiet', async ({ page }) => {
  await page.route('**/api/ingest', (r) => r.fulfill({ status: 200, contentType: 'application/json', body: '{"ok":true}' }));
  await page.goto('/');
  const crank = page.getByRole('button', { name: 'Turn the crank' });
  for (let i = 0; i < 16; i++) await crank.click();
  await page.locator('li', { hasText: 'Mainspring' }).getByRole('button', { name: 'Buy' }).click();
  await expect(page.getByText('beats a second')).toBeVisible(); // the Ephemeris is drawing now
  await page.evaluate(() => {
    const real = Date.now;
    let once = true;
    Date.now = () => {
      if (once) {
        once = false;
        throw new Error('transient failure');
      }
      return real();
    };
  });
  const alert = page.getByRole('alert').filter({ hasText: 'The orrery stopped' });
  await expect(alert).toBeVisible({ timeout: 5_000 });
  await page.keyboard.press('Escape');
  await expect(alert).toBeVisible();
  let errors = 0;
  page.on('pageerror', () => errors++);
  await page.waitForTimeout(2_000);
  expect(errors, 'errors thrown in the 2 s after the game stopped').toBeLessThan(5);
});

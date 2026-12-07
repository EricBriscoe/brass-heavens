import { test, expect } from '@playwright/test';

test('crank, buy the Mainspring, and the game survives a reload', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  await page.goto('/');
  const crank = page.getByRole('button', { name: 'Turn the crank' });
  await expect(crank).toBeVisible();
  await crank.click();
  await expect(page.getByLabel('Lumen')).toHaveText('1');
  for (let i = 0; i < 16; i++) await crank.click();
  const buy = page.locator('li', { hasText: 'Mainspring' }).getByRole('button', { name: 'Buy' });
  await expect(buy).toBeEnabled();
  await buy.click();
  await expect(page.getByText('beats a second')).toBeVisible();
  await page.screenshot({ path: 'test-results/after-mainspring.png' });
  await page.reload();
  await expect(page.getByText('beats a second')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Turn the crank' })).toHaveCount(0);
  expect(errors).toEqual([]);
});

test('a second tab pauses and can take over', async ({ context }) => {
  const a = await context.newPage();
  await a.goto('/');
  await a.getByRole('button', { name: 'Turn the crank' }).click();
  const b = await context.newPage();
  await b.goto('/');
  await expect(b.getByText('The orrery is running in another tab')).toBeVisible();
  await b.getByRole('button', { name: 'Play here instead' }).click();
  await expect(a.getByText('The orrery is running in another tab')).toBeVisible();
});

test('phone width shows the orrery and the panels', async ({ browser }) => {
  const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Turn the crank' })).toBeVisible();
  await expect(page.getByRole('tab', { name: 'Works' })).toBeVisible();
  await page.screenshot({ path: 'test-results/phone.png', fullPage: true });
});

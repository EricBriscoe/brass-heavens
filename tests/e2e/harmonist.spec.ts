import { test, expect } from '@playwright/test';

test.beforeEach(async ({ page }) => {
  await page.route('**/api/ingest', (r) => r.fulfill({ status: 200, contentType: 'application/json', body: '{"ok":true}' }));
});

test('workbench: the Harmonist retunes from its worker, and the orrery keeps turning meanwhile', async ({ context }) => {
  const first = await context.newPage();
  await first.route('**/api/ingest', (r) => r.fulfill({ status: 200, body: '{"ok":true}' }));
  await first.goto('/');
  const crank = first.getByRole('button', { name: 'Turn the crank' });
  for (let i = 0; i < 16; i++) await crank.click();
  await first.locator('li', { hasText: 'Mainspring' }).getByRole('button', { name: 'Buy' }).click();
  await expect(first.getByText('beats a second')).toBeVisible();
  await first.close({ runBeforeUnload: true }); // saves on the way out

  // A later Night: the first Harmonist, and four spheres in the Hall of Brass.
  const page = await context.newPage();
  await page.route('**/api/ingest', (r) => r.fulfill({ status: 200, body: '{"ok":true}' }));
  await page.addInitScript(() => {
    if (sessionStorage.getItem('seeded')) return;
    sessionStorage.setItem('seeded', '1');
    const s = JSON.parse(localStorage.getItem('brass-heavens/save')!);
    s.nodes['a.harm1'] = true;
    for (const i of [0, 1, 2, 3]) {
      const sp = s.halls[0].spheres[i];
      sp.owned = true;
      sp.mounted = sp.draftMounted = true;
    }
    localStorage.setItem('brass-heavens/save', JSON.stringify(s));
  });
  const problems: string[] = [];
  page.on('pageerror', (e) => problems.push(e.message));
  page.on('console', (m) => { if (m.type() === 'error' || m.type() === 'warning') problems.push(m.text()); });
  await page.goto('/');
  const ask = page.getByRole('button', { name: 'Ask the Harmonist' });
  await expect(ask).toBeEnabled();
  const bench = page.locator('aside[aria-labelledby="wb-title"]');
  const before = await bench.innerText();
  await ask.click();
  // The search runs off the main thread: the page keeps drawing frames.
  const frames = await page.evaluate(
    () => new Promise<number>((done) => {
      let n = 0;
      const t0 = performance.now();
      const tick = () => (++n, performance.now() - t0 < 500 ? requestAnimationFrame(tick) : done(n));
      requestAnimationFrame(tick);
    }),
  );
  expect(frames).toBeGreaterThan(10);
  await expect(ask).toBeEnabled({ timeout: 30_000 });
  await expect(bench).not.toHaveText(before);
  await expect(page.getByText('The Harmonist could not start')).toHaveCount(0);
  await expect(page.getByText('The Harmonist sent an unreadable answer')).toHaveCount(0);
  expect(problems).toEqual([]);
});

import { expect, type BrowserContext, type Page } from '@playwright/test';

export async function windMainspring(page: Page) {
  const crank = page.getByRole('button', { name: 'Turn the crank' });
  for (let i = 0; i < 16; i++) await crank.click();
  await page.locator('li', { hasText: 'Mainspring' }).getByRole('button', { name: 'Buy' }).click();
  await expect(page.getByText('beats a second')).toBeVisible();
}

/** A page whose save (made by a first visit that wound the Mainspring) is changed by `seed` before it loads. */
export async function seeded(context: BrowserContext, seed: (s: any) => void): Promise<Page> {
  const first = await context.newPage();
  await first.route('**/api/ingest', (r) => r.fulfill({ status: 200, body: '{"ok":true}' }));
  await first.goto('/');
  await windMainspring(first);
  await first.close({ runBeforeUnload: true }); // saves on the way out
  const page = await context.newPage();
  await page.route('**/api/ingest', (r) => r.fulfill({ status: 200, body: '{"ok":true}' }));
  await page.addInitScript((src) => {
    if (sessionStorage.getItem('seeded')) return;
    sessionStorage.setItem('seeded', '1');
    const s = JSON.parse(localStorage.getItem('brass-heavens/save')!);
    new Function('s', src)(s);
    localStorage.setItem('brass-heavens/save', JSON.stringify(s));
  }, `(${seed.toString()})(s)`);
  return page;
}

/** Four spheres on periods 1, 2, 3 and 5: a Grand Conjunction every 30 beats, and resonances to discover. */
export function fourSpheres(s: any) {
  [1, 2, 3, 5].forEach((p, i) => {
    const sp = s.halls[0].spheres[i];
    sp.owned = true;
    sp.mounted = sp.draftMounted = true;
    sp.gears = [p];
    sp.draftGears = [p];
  });
}

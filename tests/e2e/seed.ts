import { expect, type BrowserContext, type Page } from '@playwright/test';

export async function windMainspring(page: Page) {
  const crank = page.getByRole('button', { name: 'Turn the crank' });
  for (let i = 0; i < 16; i++) await crank.click();
  await page.locator('li', { hasText: 'Mainspring' }).getByRole('button', { name: 'Buy' }).click();
  await expect(page.getByText('beats a second')).toBeVisible();
}

/**
 * A page whose save (made by a first visit that wound the Mainspring) is changed by each seed, in
 * order, before it loads. Seeds run in the page, so each must be self-contained.
 */
export async function seeded(context: BrowserContext, ...seeds: ((s: any) => void)[]): Promise<Page> {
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
  }, seeds.map((f) => `(${f.toString()})(s);`).join('\n'));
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

/**
 * Copper, Tin and Iron on periods 2, 3 and 4 (gears 2, 3 and 2·2), with the 3-gear and two gear
 * slots: periods 1, 2, 3, 4, 6 and 9 can be cut. The pairs that sound live (3:2, 2:1, 4:3) are
 * already discovered, so which resonances are "new" does not change while a test runs.
 */
export function threeSpheres(s: any) {
  s.works.prime3 = true;
  s.works.depth = 2;
  for (const h of s.halls) for (const sp of h.spheres) {
    while (sp.gears.length < 2) sp.gears.push(1);
    while (sp.draftGears.length < 2) sp.draftGears.push(1);
  }
  [[2, 1], [3, 1], [2, 2]].forEach((g, i) => {
    const sp = s.halls[0].spheres[i];
    sp.owned = true;
    sp.mounted = sp.draftMounted = true;
    sp.gears = [...g];
    sp.draftGears = [...g];
  });
  for (const k of ['3:2', '2:1', '4:3']) s.codex[k] = { insight: 0, discovered: true };
}

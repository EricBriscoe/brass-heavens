import { test, expect, type Page } from '@playwright/test';
import { fourSpheres, seeded, windMainspring } from './seed';

// The game shows numbers and events, not running commentary: no lines that narrate what a button
// would cost, no notifications that repeat what is already on screen or that fire again and again.

test.beforeEach(async ({ page }) => {
  await page.route('**/api/ingest', (r) => r.fulfill({ status: 200, contentType: 'application/json', body: '{"ok":true}' }));
});

const CHATTER = /gives up the|reached level|new journal pages|Open the Journal|Take it when you are ready|Auto-Dawn:|wants a hand|returns to the sky|Wind a longer mainspring/;

/** Everything the notifications and the Workbench say over `ms`, sampled four times a second. */
async function sayings(page: Page, ms: number): Promise<string[]> {
  const seen = new Set<string>();
  const bench = page.locator('aside[aria-labelledby="wb-title"]');
  const toasts = page.getByRole('region', { name: 'Notifications' });
  for (let t = 0; t < ms; t += 250) {
    seen.add(await toasts.innerText());
    seen.add(await bench.innerText());
    await page.waitForTimeout(250);
  }
  return [...seen];
}

test('four spheres turning: nothing narrates the Workbench or repeats level-ups', async ({ context }) => {
  const page = await seeded(context, fourSpheres);
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Restart the cycle' })).toBeVisible();
  const said = await sayings(page, 8_000);
  expect(said.filter((x) => CHATTER.test(x))).toEqual([]);
});

test('new journal pages are counted on the Journal tab, with no notification', async ({ page }) => {
  await page.goto('/');
  await windMainspring(page);
  await expect(page.getByRole('tab', { name: /Journal/ })).toContainText('2');
  const said = await sayings(page, 1_500);
  expect(said.filter((x) => CHATTER.test(x))).toEqual([]);
  await expect(page.getByRole('region', { name: 'Notifications' })).toHaveText('');
});

test('Auto-Dawn takes the Dawn without a notification', async ({ context }) => {
  const page = await seeded(context, (s) => {
    s.nodes['a.dawn'] = true;
    s.auto.dawn = true;
    s.auto.dawnMinStarlight = 1;
    s.flags.dawnOpen = true;
    s.brightest = 40;
    s.nightTime = 900; // a full Night, so it pays all its Starlight
  });
  await page.goto('/');
  const said = await sayings(page, 3_000);
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { value: true, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  const starlight = await page.evaluate(() => JSON.parse(localStorage.getItem('brass-heavens/save')!).starlight);
  expect(starlight, 'the Dawn was taken').toBeGreaterThan(0);
  expect(said.filter((x) => CHATTER.test(x))).toEqual([]);
});

test('the Workbench has no free one-step solver: tuning is by hand, or by the Harmonist once bought', async ({ context }) => {
  const page = await seeded(context, fourSpheres);
  await page.goto('/');
  const bench = page.locator('aside[aria-labelledby="wb-title"]');
  await expect(bench.getByRole('button', { name: 'Restart the cycle' })).toBeVisible();
  await expect(bench.getByRole('button', { name: /Suggest/ })).toHaveCount(0);
  await expect(bench.locator('hr.rule + .buttons')).toHaveCount(0); // no divider above an empty row
});

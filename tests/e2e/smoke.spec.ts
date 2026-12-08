import { test, expect } from '@playwright/test';
import { fourSpheres, seeded } from './seed';

// These test the game, not the server: play uploads are answered locally so a run against the live
// site never adds test players to the playtest data. (Tests that inspect uploads add their own route.)
test.beforeEach(async ({ page }) => {
  await page.route('**/api/ingest', (r) => r.fulfill({ status: 200, contentType: 'application/json', body: '{"ok":true}' }));
});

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

test('a tab opened while another is playing leaves that one playing, with its progress', async ({ context }) => {
  const a = await context.newPage();
  await a.goto('/');
  const crank = a.getByRole('button', { name: 'Turn the crank' });
  const setHidden = (h: boolean) => {
    Object.defineProperty(document, 'hidden', { value: h, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  };
  for (let i = 0; i < 5; i++) await crank.click();
  await a.evaluate(setHidden, true); // saves at 5 Lumen
  await a.evaluate(setHidden, false);
  for (let i = 0; i < 4; i++) await crank.click();
  const b = await context.newPage();
  await b.goto('/');
  await expect(b.getByText('The orrery is running in another tab')).toBeVisible();
  await b.close();
  await a.bringToFront();
  await crank.click();
  await a.evaluate(setHidden, true); // the next save
  await a.evaluate(setHidden, false);
  await a.waitForTimeout(300);
  await expect(a.getByText('The orrery is running in another tab')).not.toBeVisible();
  await a.reload(); // pagehide saves; the reload loads what was saved
  await expect(a.getByLabel('Lumen', { exact: true })).toHaveText('10');
});

test('playtest: what happens while the player is away is recorded too', async ({ context }) => {
  const ok = { status: 200, contentType: 'application/json', body: '{"ok":true}' };
  const first = await context.newPage();
  await first.route('**/api/ingest', (r) => r.fulfill(ok));
  await first.goto('/');
  await first.getByRole('button', { name: 'That’s fine' }).click();
  await windMainspring(first);
  await first.close({ runBeforeUnload: true }); // saves on the way out
  // Ten minutes away, and the Mainspring's journal page not yet written: catching up writes it.
  const page = await context.newPage();
  await page.addInitScript(() => {
    if (sessionStorage.getItem('seeded')) return;
    sessionStorage.setItem('seeded', '1');
    const s = JSON.parse(localStorage.getItem('brass-heavens/save')!);
    delete s.journal.spring;
    s.savedAt = Date.now() - 600_000;
    localStorage.setItem('brass-heavens/save', JSON.stringify(s));
  });
  const sent: string[] = []; // this page's uploads only
  await page.route('**/api/ingest', (r) => {
    sent.push(r.request().postData() ?? '');
    return r.fulfill(ok);
  });
  await page.goto('/');
  await expect
    .poll(() => sent.some((b) => b.includes('"k":"ev"') && b.includes('"spring"')), { timeout: 30_000 })
    .toBe(true);
});

for (const [name, viewport] of [['desktop', { width: 1400, height: 900 }], ['phone', { width: 390, height: 844 }]] as const) {
  test(`notifications cover neither the crank, the tabs nor the first prompts (${name})`, async ({ browser }) => {
    const context = await browser.newContext({ viewport });
    const page = await seeded(context, fourSpheres);
    await page.goto('/');
    await page.evaluate(() => window.scrollTo(0, 0));
    const toast = page.getByRole('region', { name: 'Notifications' }).locator('.toast', { hasText: 'Discovered' }).first();
    await expect(toast).toBeVisible({ timeout: 15_000 });
    const t = (await toast.boundingBox())!;
    const covered = async (el: import('@playwright/test').Locator) => {
      const b = await el.boundingBox();
      return !!b && t.x < b.x + b.width && b.x < t.x + t.width && t.y < b.y + b.height && b.y < t.y + t.height;
    };
    expect(await covered(page.getByRole('button', { name: 'Crank', exact: true })), 'covers the crank').toBe(false);
    expect(await covered(page.getByRole('tab', { name: 'Works' })), 'covers the tabs').toBe(false);
    expect(await covered(page.getByRole('button', { name: 'That’s fine' })), 'covers the playtest notice').toBe(false);
    expect(await covered(page.getByRole('button', { name: 'Turn sound on' })), 'covers the sound prompt').toBe(false);
    expect(t.y + t.height).toBeLessThanOrEqual(viewport.height);
    await context.close();
  });
}

test('a tab whose frames stopped (as in the background) saves the time its state is at, so the time away is not lost', async ({ page }) => {
  await page.clock.install();
  await page.goto('/');
  await windMainspring(page);
  // No frames run while ten minutes pass, as for a hidden tab; then the tab saves (closing, or taken over).
  const t0 = await page.evaluate(() => Date.now());
  await page.clock.pauseAt(t0 + 500);
  await page.clock.setSystemTime(t0 + 500 + 600_000);
  await hide(page);
  const lag = await page.evaluate(() => Date.now() - JSON.parse(localStorage.getItem('brass-heavens/save')!).savedAt);
  expect(lag, 'the save is stamped with the time its state reflects').toBeGreaterThan(590_000);
});

test('phone width shows the orrery and the panels', async ({ browser }) => {
  const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Turn the crank' })).toBeVisible();
  await expect(page.getByRole('tab', { name: 'Works' })).toBeVisible();
  await page.screenshot({ path: 'test-results/phone.png', fullPage: true });
});

test('a corrupt save falls back to the newest backup and says so', async ({ page }) => {
  await page.goto('/');
  for (let i = 0; i < 5; i++) await page.getByRole('button', { name: 'Turn the crank' }).click();
  await page.reload(); // pagehide saves
  const good = await page.evaluate(() => localStorage.getItem('brass-heavens/save')!);
  // Before the app's scripts run on the next load, damage the primary save and keep a good backup.
  await page.addInitScript((g) => {
    if (sessionStorage.getItem('corrupted')) return;
    sessionStorage.setItem('corrupted', '1');
    localStorage.setItem('brass-heavens/save', '{"version":1,"garbage');
    localStorage.setItem('brass-heavens/backup-1', g);
  }, good);
  await page.reload();
  await expect(page.getByText('newest backup was loaded')).toBeVisible();
  await page.getByRole('button', { name: 'Understood' }).click();
  await expect(page.getByLabel('Lumen')).toHaveText('5');
  expect(await page.evaluate(() => localStorage.getItem('brass-heavens/damaged'))).toContain('garbage');
});

test('a bad import leaves the game untouched', async ({ page }) => {
  await page.goto('/');
  for (let i = 0; i < 3; i++) await page.getByRole('button', { name: 'Turn the crank' }).click();
  await page.getByRole('button', { name: 'Settings' }).click();
  await page.getByLabel('Paste a save to import it').fill('BH1:not a save at all');
  await page.getByRole('button', { name: 'Import save' }).click();
  await expect(page.getByText('could not be read, so nothing was changed')).toBeVisible();
  await page.getByRole('button', { name: 'Close' }).click();
  await expect(page.getByLabel('Lumen')).toHaveText('3');
});

test('a focused toast stays until dismissed, then focus goes back', async ({ context }) => {
  const page = await seeded(context, fourSpheres);
  await page.goto('/');
  const crank = page.getByRole('button', { name: 'Crank', exact: true });
  await crank.focus();
  const region = page.getByRole('region', { name: 'Notifications' });
  const toast = region.locator('.toast', { hasText: 'Discovered' }).first();
  await expect(toast).toBeVisible({ timeout: 15_000 });
  const text = await toast.innerText();
  await toast.getByRole('button', { name: 'Dismiss notification' }).focus();
  await page.waitForTimeout(7_000); // past the 6 s lifetime
  await expect(region.getByText(text.replace('×', '').trim())).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(region.getByText(text.replace('×', '').trim())).toHaveCount(0);
  // Focus moves to the next notification while any remain, then back where it came from.
  // (Focus moves on the next frame, so look after a short wait.)
  for (let i = 0; i < 10; i++) {
    await page.waitForTimeout(150);
    if ((await region.locator(':focus').count()) === 0) break;
    await page.keyboard.press('Enter');
  }
  await expect(crank).toBeFocused();
});

test('Esc cannot close the other-tab notice', async ({ context }) => {
  const a = await context.newPage();
  await a.goto('/');
  // The Wasm can start after the load event; until it has, A is not listening for B's hello, B takes
  // the game, and the notice shows on A instead.
  await expect(a.getByRole('button', { name: 'Turn the crank' })).toBeVisible();
  const b = await context.newPage();
  await b.goto('/');
  const notice = b.getByRole('dialog', { name: 'The orrery is running in another tab' });
  await expect(notice).toBeVisible();
  await b.keyboard.press('Escape');
  await b.keyboard.press('Escape');
  await expect(notice).toBeVisible();
});

async function windMainspring(page: import('@playwright/test').Page) {
  const crank = page.getByRole('button', { name: 'Turn the crank' });
  for (let i = 0; i < 16; i++) await crank.click();
  await page.locator('li', { hasText: 'Mainspring' }).getByRole('button', { name: 'Buy' }).click();
  await expect(page.getByText('beats a second')).toBeVisible();
}

test('review #5: time away is measured by the wall clock (sleep) and shows the Almanac', async ({ page }) => {
  await page.clock.install();
  await page.goto('/');
  await windMainspring(page);
  await page.getByRole('button', { name: 'Not now' }).click();
  // The laptop sleeps for ten hours: the wall clock jumps, the monotonic clock does not.
  await page.clock.setSystemTime(Date.now() + 10 * 3600 * 1000); // past the 8-hour mainspring
  await expect(page.getByRole('dialog', { name: 'The Almanac' })).toBeVisible({ timeout: 5000 });
  await expect(page.getByRole('dialog', { name: 'The Almanac' })).toContainText('mainspring ran down');
});

test('review #7: the game asks the browser to keep its storage', async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as unknown as { __persist: number };
    w.__persist = 0;
    if (navigator.storage) navigator.storage.persist = async () => { w.__persist++; return true; };
  });
  await page.goto('/');
  await expect.poll(() => page.evaluate(() => (window as unknown as { __persist: number }).__persist)).toBeGreaterThan(0);
});

test('review #4: a running tuning can be restarted to time a comet', async ({ page }) => {
  await page.goto('/');
  await windMainspring(page);
  await expect(page.getByRole('button', { name: 'Restart the cycle' })).toBeEnabled();
});

test('review #1: a stale tab that wakes up does not overwrite the newer save', async ({ context }) => {
  const a = await context.newPage();
  await a.goto('/');
  for (let i = 0; i < 3; i++) await a.getByRole('button', { name: 'Turn the crank' }).click();
  // B saves newer progress without A hearing about it (A was frozen).
  await a.evaluate(() => {
    localStorage.setItem('brass-heavens/writer', 'someone-else.1');
  });
  await a.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
  await expect(a.getByText('The orrery is running in another tab')).toBeVisible();
});

test('crank: script-made clicks and a held Enter key do not turn the crank', async ({ page }) => {
  await page.goto('/');
  const crank = page.getByRole('button', { name: 'Turn the crank' });
  await crank.evaluate((el) => { for (let i = 0; i < 50; i++) (el as HTMLButtonElement).click(); });
  await crank.focus();
  await page.keyboard.down('Enter'); // one real press
  for (let i = 0; i < 30; i++) await page.keyboard.down('Enter'); // auto-repeat
  await page.keyboard.up('Enter');
  await page.waitForTimeout(300);
  await expect(page.getByLabel('Lumen', { exact: true })).toHaveText('1');
});

test('crank: a fast spam of real clicks all counts', async ({ page }) => {
  await page.goto('/');
  const crank = page.getByRole('button', { name: 'Turn the crank' });
  for (let i = 0; i < 24; i++) await crank.click({ delay: 0 });
  await expect(page.getByLabel('Lumen', { exact: true })).toHaveText('24');
});

async function hide(page: import('@playwright/test').Page) {
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { value: true, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
}

test('playtest: nothing is sent before the notice is answered, or after "Don\'t send my play"', async ({ page }) => {
  const sent: string[] = [];
  await page.route('**/api/ingest', (r) => { sent.push(r.request().postData() ?? ''); return r.fulfill({ status: 200, body: '{"ok":true}' }); });
  await page.goto('/');
  for (let i = 0; i < 5; i++) await page.getByRole('button', { name: 'Turn the crank' }).click();
  await hide(page);
  await page.waitForTimeout(500);
  expect(sent).toHaveLength(0);
  await page.getByRole('button', { name: 'Don’t send my play' }).click();
  await hide(page);
  await page.waitForTimeout(500);
  expect(sent).toHaveLength(0);
});

test('playtest: after "That\'s fine", play is sent with crank presses batched', async ({ page }) => {
  const recs: { k: string; d: { c?: string; n?: number } }[] = [];
  await page.route('**/api/ingest', (r) => { recs.push(...JSON.parse(r.request().postData() ?? '{}').recs); return r.fulfill({ status: 200, body: '{"ok":true}' }); });
  await page.goto('/');
  const crank = page.getByRole('button', { name: 'Turn the crank' });
  for (let i = 0; i < 20; i++) await crank.click({ delay: 0 });
  await page.getByRole('button', { name: 'That’s fine' }).click();
  await expect.poll(() => recs.length).toBeGreaterThan(0);
  const cranks = recs.filter((r) => r.k === 'act' && r.d.c === 'crank');
  expect(cranks.reduce((a, r) => a + (r.d.n ?? 1), 0)).toBe(20);
  expect(cranks.length).toBeLessThan(20);
  expect(recs.some((r) => r.k === 'snap')).toBe(true);
});

test('workbench: a bought sphere and a changed period show without reloading', async ({ page }) => {
  await page.clock.install();
  await page.goto('/');
  await page.getByRole('button', { name: 'That’s fine' }).click();
  await windMainspring(page);
  await page.getByRole('button', { name: 'Not now' }).click();
  // Change Copper's period: the picker must show the new period.
  const copper = page.getByRole('group', { name: 'Copper period' });
  await copper.getByRole('button', { name: 'Longer' }).click();
  await expect(copper.locator('button.value')).toHaveText('2');
  // Buy Tin: its row must appear.
  await page.clock.runFor(110_000);
  await page.locator('li', { hasText: 'Tin sphere' }).getByRole('button', { name: 'Buy' }).click();
  await expect(page.getByRole('group', { name: 'Tin period' })).toBeVisible();
});

test('sandbox: opening a sandbox leaves the player’s own unsent play in place', async ({ context }) => {
  const game = await context.newPage();
  await game.goto('/');
  for (let i = 0; i < 3; i++) await game.getByRole('button', { name: 'Turn the crank' }).click();
  await game.close({ runBeforeUnload: true }); // notice unanswered: play is held on the device
  const sandbox = await context.newPage();
  await sandbox.goto('/?sandbox');
  await expect(sandbox.getByRole('region', { name: 'Sandbox' })).toBeVisible();
  const held = await sandbox.evaluate(() => JSON.parse(localStorage.getItem('brass-heavens/telemetry-queue') ?? '[]').length);
  expect(held).toBeGreaterThan(0);
});

test('playtest: play is never sent while the notice is unanswered, however long', async ({ page }) => {
  const sent: string[] = [];
  await page.clock.install();
  await page.route('**/api/ingest', (r) => { sent.push(r.request().postData() ?? ''); return r.fulfill({ status: 200, body: '{"ok":true}' }); });
  await page.goto('/');
  for (let i = 0; i < 5; i++) await page.getByRole('button', { name: 'Turn the crank' }).click();
  await page.clock.fastForward(5 * 60_000); // jump past the old 2-minute grace; due timers fire once
  await hide(page);
  await page.waitForTimeout(300);
  expect(sent).toHaveLength(0);
});

test('playtest: "Don\'t send my play" asks the server to delete anything sent before', async ({ page }) => {
  const forgets: string[] = [];
  await page.route('**/api/forget', (r) => { forgets.push(r.request().postData() ?? ''); return r.fulfill({ status: 200, body: '{"ok":true}' }); });
  await page.goto('/');
  await page.getByRole('button', { name: 'Don’t send my play' }).click();
  await expect.poll(() => forgets.length).toBe(1);
});

test('playtest: turning sending off in one tab stops every tab', async ({ context }) => {
  const a = await context.newPage();
  await a.route('**/api/ingest', (r) => r.fulfill({ status: 200, body: '{"ok":true}' }));
  await a.goto('/');
  await a.getByRole('button', { name: 'That’s fine' }).click();
  const b = await context.newPage();
  const fromB: string[] = [];
  await b.route('**/api/ingest', (r) => { fromB.push(r.request().postData() ?? ''); return r.fulfill({ status: 200, body: '{"ok":true}' }); });
  await b.goto('/');
  await expect(b.getByText('The orrery is running in another tab')).toBeVisible();
  await b.getByRole('button', { name: 'Play here instead' }).click();
  await b.getByRole('button', { name: 'Settings' }).click();
  await b.getByLabel('Send my play to the maker').uncheck();
  await b.getByRole('button', { name: 'Close' }).click();
  // Tab A never heard about the change directly; it must not send anything more.
  const fromA: string[] = [];
  await a.unroute('**/api/ingest');
  await a.route('**/api/ingest', (r) => { fromA.push(r.request().postData() ?? ''); return r.fulfill({ status: 200, body: '{"ok":true}' }); });
  await hide(a);
  await a.waitForTimeout(500);
  expect(fromA).toHaveLength(0);
});

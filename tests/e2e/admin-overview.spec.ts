import { test, expect } from '@playwright/test';
// Runs only against `wrangler dev` (or the live Worker) with the admin token in the environment.
const token = process.env.ADMIN_TOKEN!;
test.skip(!token, 'needs ADMIN_TOKEN, the Worker’s admin token (.dev.vars locally)');

test('admin: the token gate, the players table, the funnel and errors shown as text', async ({ page, request }) => {
  const player = `rust-${Date.now().toString(36)}`;
  const recs = [
    { i: `${player}.1`, k: 'metric', at: Date.now(), gt: 0, d: { play: 125, night: 1, age: 1, codex: 3 } },
    { i: `${player}.2`, k: 'milestone', at: Date.now(), gt: 0, d: { id: 'res1', play: 125 } },
    { i: `${player}.3`, k: 'err', at: Date.now(), gt: 0, d: { where: 'frame', msg: 'boom <b>x</b>' } },
  ];
  expect((await request.post('/api/ingest', { data: { v: 1, player, session: `${player}-s`, build: 'test', name: `Rusty <i> ${player}`, device: { browser: 'Chrome', mobile: false }, recs } })).status()).toBe(200);
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto('/admin/');
  await page.getByLabel('Admin token').fill('wrong');
  await page.getByRole('button', { name: 'Open' }).click();
  await expect(page.getByRole('alert')).toHaveText('That token was refused.');
  await page.getByLabel('Admin token').fill(token);
  await page.getByRole('button', { name: 'Open' }).click();
  const row = page.getByRole('row', { name: new RegExp(`Rusty <i> ${player}`) });
  await expect(row).toContainText('2:05');
  await expect(row).toContainText('Chrome desktop');
  await expect(page.getByRole('row', { name: /First resonance/ })).toContainText('2–4 min'); // median rounds to 0.1 min
  await expect(page.getByText('frame: boom <b>x</b>').first()).toBeVisible(); // shown as text, not markup
  await row.getByRole('button').click();
  await expect(page).toHaveURL(new RegExp(`#player=${player}`));
  await page.getByRole('button', { name: '← All players' }).click();
  await page.reload();
  await expect(page.getByRole('heading', { name: /Players \(/ })).toBeVisible(); // still signed in (this tab)
  expect(errors).toEqual([]);
  await request.delete(`/api/admin/player/${player}`, { headers: { authorization: `Bearer ${token}` } });
});

test('admin: a player page shows growth, snapshots, a filterable log, and deletes after asking', async ({ page, context, request }) => {
  const player = `page-${Date.now().toString(36)}`;
  const t = Date.now() - 600_000;
  const recs = [
    { i: `${player}.1`, k: 'metric', at: t, gt: 60, d: { play: 60, night: 1, age: 1, codex: 2, lumen: 1.5, rate: 0.2 } },
    { i: `${player}.2`, k: 'metric', at: t + 60_000, gt: 120, d: { play: 120, night: 1, age: 2, codex: 3, lumen: 3.25, rate: 1.1 } },
    { i: `${player}.3`, k: 'milestone', at: t + 61_000, gt: 121, d: { id: 'res1', play: 100 } },
    { i: `${player}.4`, k: 'act', at: t + 62_000, gt: 122, d: { c: 'crank', n: 4, moved: 2, ms: 1500 } },
    { i: `${player}.5`, k: 'ui', at: t + 63_000, gt: 123, d: { what: 'tab', tab: 'Works' } },
    { i: `${player}.6`, k: 'flag', at: t + 64_000, gt: 124, d: { what: 'crank-rhythm', meanMs: 50, cv: 0.0123 } },
    { i: `${player}.7`, k: 'snap', at: t + 65_000, gt: 125, d: { reason: 'periodic', night: 1, age: 2, play: 125, save: 'BH1:test-save' } },
  ];
  expect((await request.post('/api/ingest', { data: { v: 1, player, session: `${player}-s`, build: 'b42', name: `Page ${player}`, device: { browser: 'Firefox', mobile: true, w: 390, h: 844 }, recs } })).status()).toBe(200);
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto('/admin/');
  await page.getByLabel('Admin token').fill(token);
  await page.getByRole('button', { name: 'Open' }).click();
  await page.getByRole('button', { name: `Page ${player}` }).click();
  await expect(page.getByRole('heading', { name: `Page ${player}` })).toBeVisible();
  await expect(page.getByText('Firefox phone/tablet 390×844 · build b42')).toBeVisible();
  await expect(page.getByText('2:00 played · Night 1 · Age 2 · Codex 3')).toBeVisible();
  await expect(page.getByRole('img', { name: 'Lumen held (log₁₀): from 10^1.5 to 10^3.3 over 2:00 of play. Use the arrow keys to read values.' })).toBeVisible();
  await page.getByRole('img', { name: /Income per second/ }).focus();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('status')).toContainText('1:00 of play');
  await expect(page.getByRole('status')).toContainText('10^0.2');
  const log = page.getByRole('table').filter({ hasText: 'Game time' });
  await expect(log).toContainText('Cranked ×4, moved 2 beats over 1.5 s');
  await expect(log).toContainText('Milestone: First resonance');
  await expect(log).toContainText('Flag: crank-rhythm (every 50 ms, variation 1.2%)');
  await expect(log).not.toContainText('UI: tab Works');
  await page.getByRole('checkbox', { name: 'ui' }).check();
  await expect(log).toContainText('UI: tab Works');
  const [sandbox] = await Promise.all([context.waitForEvent('page'), page.getByRole('button', { name: 'Open in sandbox' }).click()]);
  expect(await sandbox.evaluate(() => localStorage.getItem('brass-heavens/sandbox'))).toBe('BH1:test-save');
  expect(new URL(sandbox.url()).search).toBe('?sandbox');
  await sandbox.close();
  await page.getByRole('button', { name: 'Delete this player’s data' }).click();
  await expect(page.getByRole('dialog', { name: 'Delete this player’s data?' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Keep it' })).toBeFocused();
  await page.getByRole('button', { name: 'Keep it' }).click();
  await expect(page.getByRole('dialog')).toBeHidden();
  await page.getByRole('button', { name: 'Delete this player’s data' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByRole('heading', { name: /Players \(/ })).toBeVisible();
  await expect(page.getByRole('button', { name: `Page ${player}` })).toHaveCount(0);
  expect((await request.get(`/api/admin/player/${player}`, { headers: { authorization: `Bearer ${token}` } })).status()).toBe(404);
  expect(errors).toEqual([]);
});

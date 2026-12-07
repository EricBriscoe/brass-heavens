import { test, expect } from '@playwright/test';
// Runs only against `wrangler dev` (or the live Worker) with the admin token in the environment.
const token = process.env.ADMIN_TOKEN!;
test.skip(!token || !process.env.PW_BASE_URL, 'needs the Worker and ADMIN_TOKEN');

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

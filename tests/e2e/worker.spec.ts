import { test, expect } from '@playwright/test';

// Runs only against `wrangler dev` (or the live Worker) with the admin token in the environment.
const token = process.env.ADMIN_TOKEN;
test.skip(!token, 'needs ADMIN_TOKEN, the Worker’s admin token (.dev.vars locally)');
const auth = { authorization: `Bearer ${token}` };

test('worker: a played session reaches the admin API, and can be deleted', async ({ page, request }) => {
  await page.goto('/');
  const sent = page.waitForResponse((r) => r.url().endsWith('/api/ingest') && r.status() === 200);
  for (let i = 0; i < 6; i++) await page.getByRole('button', { name: 'Turn the crank' }).click();
  await page.getByRole('button', { name: 'That’s fine' }).click();
  await sent;
  await page.route('**/api/ingest', (r) => r.abort()); // nothing more from this tab, so the delete below is final
  const player = await page.evaluate(() => localStorage.getItem('brass-heavens/player'));
  const res = await request.get(`/api/admin/player/${player}`, { headers: auth });
  expect(res.status()).toBe(200);
  const body = await res.json();
  expect(body.events.some((e: { kind: string; data: string }) => e.kind === 'act' && JSON.parse(e.data).c === 'crank')).toBe(true);
  expect(body.snapshots.length).toBeGreaterThan(0);
  const snap = await request.get(`/api/admin/snapshot/${body.snapshots[0].id}`, { headers: auth });
  expect((await snap.json()).save).toMatch(/^BH1:/);
  const overview = await (await request.get('/api/admin/overview', { headers: auth })).json();
  expect(overview.players.some((p: { id: string }) => p.id === player)).toBe(true);

  expect((await request.get('/api/admin/overview')).status()).toBe(401);
  expect((await request.get('/api/admin/overview', { headers: { authorization: 'Bearer nope' } })).status()).toBe(401);
  expect((await request.post('/api/ingest', { data: '{"v":2}' })).status()).toBe(400);

  expect((await request.post('/api/forget', { data: { player } })).status()).toBe(200);
  expect((await request.get(`/api/admin/player/${player}`, { headers: auth })).status()).toBe(404);
});

test('worker: the service worker never caches the API, and the admin page never replaces the offline game', async ({ page, request }) => {
  await page.goto('/');
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.reload(); // now controlled by the service worker
  const id = `sw-test-${Date.now()}`;
  // Other tests add and delete players meanwhile, so this looks for its own player, not a count.
  const listed = () => page.evaluate(async ([h, id]) => (await (await fetch('/api/admin/overview', { headers: h as Record<string, string> })).json()).players.some((p: { id: string }) => p.id === id), [auth, id] as const);
  expect(await listed()).toBe(false);
  const batch = { v: 1, player: id, session: `${id}-s`, build: 't', recs: [{ i: `${id}.1`, k: 'ui', at: Date.now(), gt: 0, d: {} }] };
  expect((await request.post('/api/ingest', { data: batch })).status()).toBe(200);
  expect(await listed()).toBe(true);
  expect(await page.evaluate(async () => (await (await caches.open((await caches.keys())[0])).keys()).filter((r) => r.url.includes('/api/')).length)).toBe(0);
  await page.goto('/admin/');
  const offline = await page.evaluate(async () => (await (await caches.match('/'))?.text()) ?? '');
  expect(offline).not.toContain('Playtest review');
  await request.post('/api/forget', { data: { player: id } });
});

test('admin: a played session is listed, its replay draws and scrubs, and a snapshot opens in the sandbox without saving', async ({ page, context, request }) => {
  await page.addInitScript(() => localStorage.setItem('brass-heavens/player-name', 'E2E Tester'));
  await page.goto('/');
  for (let i = 0; i < 16; i++) await page.getByRole('button', { name: 'Turn the crank' }).click();
  await page.locator('li', { hasText: 'Mainspring' }).getByRole('button', { name: 'Buy' }).click();
  const sent = page.waitForResponse((r) => r.url().endsWith('/api/ingest') && r.status() === 200);
  await page.getByRole('button', { name: 'That’s fine' }).click();
  await sent;
  await page.route('**/api/ingest', (r) => r.abort());
  const player = await page.evaluate(() => localStorage.getItem('brass-heavens/player'));
  await page.close({ runBeforeUnload: true }); // the game saves on the way out and stops

  const admin = await context.newPage();
  await admin.goto('/admin/');
  const save = await admin.evaluate(() => localStorage.getItem('brass-heavens/save'));
  await admin.getByLabel('Admin token').fill(token!);
  await admin.getByRole('button', { name: 'Open' }).click();
  await expect(admin.getByRole('heading', { name: 'Milestones' })).toBeVisible();
  await admin.getByRole('button', { name: /E2E Tester/ }).first().click();
  await expect(admin.getByRole('img', { name: /Replay of the orrery/ })).toBeVisible();
  const scrub = admin.getByLabel('Replay position');
  await scrub.evaluate((el: HTMLInputElement) => { el.value = el.max; el.dispatchEvent(new Event('input', { bubbles: true })); });
  await expect(admin.getByTestId('replay-readout')).toContainText('Mainspring wound');
  const [sandbox] = await Promise.all([context.waitForEvent('page'), admin.getByRole('button', { name: 'Open in sandbox' }).first().click()]);
  await expect(sandbox.getByRole('region', { name: 'Sandbox' })).toBeVisible();
  await sandbox.getByRole('button', { name: 'Crank' }).click();
  await sandbox.close();
  expect(await admin.evaluate(() => localStorage.getItem('brass-heavens/save'))).toBe(save);
  await request.post('/api/forget', { data: { player } });
});

test('worker: a deleted player stays deleted, even if an old upload arrives later', async ({ request }) => {
  const player = `late-${Date.now().toString(36)}`;
  const batch = (i: string) => ({ v: 1, player, session: `${player}-s`, build: 'test', recs: [{ i, k: 'act', at: Date.now(), gt: 0, d: { c: 'crank' } }] });
  expect((await request.post('/api/ingest', { data: batch(`${player}.1`) })).status()).toBe(200);
  expect((await request.post('/api/forget', { data: { player } })).status()).toBe(200);
  expect((await request.post('/api/ingest', { data: batch(`${player}.2`) })).status()).toBe(410);
  expect((await request.get(`/api/admin/player/${player}`, { headers: auth })).status()).toBe(404);
});

test('worker: the overview sends only the fields the dashboard shows', async ({ request }) => {
  const player = `lean-${Date.now().toString(36)}`;
  const metric = { play: 61, night: 1, age: 1, codex: 2, padding: 'x'.repeat(10_000) };
  const recs = [{ i: `${player}.1`, k: 'metric', at: Date.now(), gt: 0, d: metric }];
  expect((await request.post('/api/ingest', { data: { v: 1, player, session: `${player}-s`, build: 'test', recs } })).status()).toBe(200);
  const overview = await (await request.get('/api/admin/overview', { headers: auth })).json();
  const row = overview.players.find((p: { id: string }) => p.id === player);
  expect(JSON.parse(row.last_metric)).toEqual({ play: 61, night: 1, age: 1, codex: 2 });
  await request.delete(`/api/admin/player/${player}`, { headers: auth });
});

test('admin: leaving a player while their replay is still downloading leaves the dashboard working', async ({ page, context, request }) => {
  await page.addInitScript(() => localStorage.setItem('brass-heavens/player-name', 'E2E Leaver'));
  await page.goto('/');
  await page.getByRole('button', { name: 'Turn the crank' }).click();
  const sent = page.waitForResponse((r) => r.url().endsWith('/api/ingest') && r.status() === 200);
  await page.getByRole('button', { name: 'That’s fine' }).click();
  await sent;
  const player = await page.evaluate(() => localStorage.getItem('brass-heavens/player'));
  await page.route('**/api/ingest', (r) => r.abort());
  await page.close({ runBeforeUnload: true });

  const admin = await context.newPage();
  const problems: string[] = [];
  admin.on('pageerror', (e) => problems.push(e.message));
  admin.on('console', (m) => { if (m.type() === 'error') problems.push(m.text()); });
  admin.on('response', (r) => { if (r.status() >= 400) problems.push(`${r.status()} ${r.url()}`); });
  await admin.goto('/admin/');
  await admin.getByLabel('Admin token').fill(token!);
  await admin.getByRole('button', { name: 'Open' }).click();
  // The replay's first snapshot arrives only after the admin has gone back to the list.
  await admin.route('**/api/admin/snapshot/**', async (r) => { await new Promise((d) => setTimeout(d, 1500)); await r.continue(); });
  await admin.getByRole('button', { name: /E2E Leaver/ }).first().click();
  await admin.getByRole('button', { name: /All players/ }).click();
  await admin.waitForTimeout(2500);
  await admin.unroute('**/api/admin/snapshot/**');
  await admin.getByRole('button', { name: /E2E Leaver/ }).first().click();
  await expect(admin.getByRole('img', { name: /Replay of the orrery/ })).toBeVisible();
  expect(problems).toEqual([]);
  await request.post('/api/forget', { data: { player } });
});

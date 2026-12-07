import { test, expect, type Page } from '@playwright/test';

// Safari pauses Web Audio on its own (sleep, a background tab, a change of output device). The music
// must come back by itself once the page is in use again, not only after a reload.

test.beforeEach(async ({ page }) => {
  await page.route('**/api/ingest', (r) => r.fulfill({ status: 200, contentType: 'application/json', body: '{"ok":true}' }));
  await page.addInitScript(() => {
    const C = window.AudioContext;
    const au: any = ((window as any).__au = { osc: 0 });
    (window as any).AudioContext = class extends C {
      constructor(...a: any[]) {
        super(...a);
        au.ctx = this;
      }
    };
    const create = BaseAudioContext.prototype.createOscillator;
    BaseAudioContext.prototype.createOscillator = function () {
      au.osc++;
      return create.call(this);
    };
  });
});

const audio = (page: Page) =>
  page.evaluate(() => {
    const au = (window as any).__au;
    return { state: au.ctx?.state as string | undefined, osc: au.osc as number };
  });

async function playWithSound(page: Page) {
  await page.goto('/');
  const crank = page.getByRole('button', { name: 'Turn the crank' });
  for (let i = 0; i < 16; i++) await crank.click();
  await page.locator('li', { hasText: 'Mainspring' }).getByRole('button', { name: 'Buy' }).click();
  await page.getByRole('button', { name: 'Turn sound on' }).click();
  await expect.poll(async () => (await audio(page)).osc, { timeout: 5_000 }).toBeGreaterThan(0);
}

async function pauseLikeSafari(page: Page) {
  await page.evaluate(() => (window as any).__au.ctx.suspend());
  await expect.poll(async () => (await audio(page)).state).toBe('suspended');
}

test('the music comes back after the browser pauses it, when the player returns to the tab', async ({ page }) => {
  await playWithSound(page);
  await pauseLikeSafari(page);
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { value: false, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await expect.poll(async () => (await audio(page)).state, { timeout: 3_000 }).toBe('running');
  const before = (await audio(page)).osc;
  await expect.poll(async () => (await audio(page)).osc, { timeout: 5_000 }).toBeGreaterThan(before);
});

test('the music comes back after the browser pauses it, at the next click', async ({ page }) => {
  await playWithSound(page);
  await pauseLikeSafari(page);
  await page.getByRole('button', { name: 'Crank', exact: true }).click();
  await expect.poll(async () => (await audio(page)).state, { timeout: 3_000 }).toBe('running');
});

test('muted music stays paused: returning to the tab does not start it', async ({ page }) => {
  await playWithSound(page);
  await page.getByRole('button', { name: 'Settings' }).click();
  await page.getByRole('dialog').getByRole('checkbox', { name: 'On', exact: true }).uncheck(); // Sound: on
  await page.keyboard.press('Escape');
  await pauseLikeSafari(page);
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
  await page.mouse.click(700, 450);
  await page.waitForTimeout(1_000);
  expect((await audio(page)).state).toBe('suspended');
});

import { test, expect, type Page } from '@playwright/test';
import { seeded, threeSpheres } from './seed';

// Safari pauses Web Audio on its own (sleep, a background tab, a change of output device). The music
// must come back by itself once the page is in use again, not only after a reload.

// Every page in the context (seeded ones too) counts the oscillators it creates.
test.beforeEach(async ({ context }) => {
  await context.route('**/api/ingest', (r) => r.fulfill({ status: 200, contentType: 'application/json', body: '{"ok":true}' }));
  await context.addInitScript(() => {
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

// Trying a draft on the Workbench. The page's clock is paused while counting, so the orrery's own
// bells (driven by animation frames) are still and every new oscillator is the audition's.
// Each bell note is four oscillators (its partials).

async function benchWithSound(context: any) {
  const page = await seeded(context, threeSpheres, (s: any) => {
    s.settings.muted = false;
    s.settings.soundPrompted = true;
  });
  await page.clock.install();
  await page.goto('/');
  await page.getByRole('heading', { name: 'Workbench' }).click(); // the first gesture starts the sound
  await expect.poll(async () => (await audio(page)).state, { timeout: 5_000 }).toBe('running');
  await page.clock.pauseAt((await page.evaluate(() => Date.now())) + 100);
  return page;
}

test('changing a period plays the new chord', async ({ context }) => {
  const page = await benchWithSound(context);
  const before = (await audio(page)).osc;
  await page.getByRole('group', { name: 'Copper period' }).getByRole('button', { name: 'Longer' }).click();
  await expect.poll(async () => (await audio(page)).osc - before, { timeout: 2_000 }).toBeGreaterThanOrEqual(12); // 3 notes
});

test('Listen rings the whole draft; with the sound off it is unavailable', async ({ context }) => {
  const page = await benchWithSound(context);
  const listen = page.getByRole('button', { name: 'Listen', exact: true });
  let before = (await audio(page)).osc;
  await listen.click();
  await expect.poll(async () => (await audio(page)).osc - before, { timeout: 2_000 }).toBeGreaterThanOrEqual(24); // 3 notes, then the chord
  await page.getByRole('button', { name: 'Settings' }).click();
  await page.getByRole('dialog').getByRole('checkbox', { name: 'On', exact: true }).uncheck(); // Sound: on
  await page.keyboard.press('Escape');
  await expect(listen).toBeDisabled();
  before = (await audio(page)).osc;
  await page.getByRole('group', { name: 'Copper period' }).getByRole('button', { name: 'Longer' }).click();
  await expect(page.getByRole('group', { name: 'Copper period' }).locator('button.value')).toHaveText('3');
  await page.waitForTimeout(500);
  expect((await audio(page)).osc).toBe(before);
});

test('stepping fast does not silence the live music', async ({ context }) => {
  const page = await benchWithSound(context);
  const copper = page.getByRole('group', { name: 'Copper period' });
  for (let i = 0; i < 10; i++) {
    await copper.getByRole('button', { name: 'Longer' }).click();
    await copper.getByRole('button', { name: 'Shorter' }).click();
  }
  const before = (await audio(page)).osc;
  await page.clock.runFor(4_000); // four beats of the orrery, well before the auditions' notes have ended
  expect((await audio(page)).osc).toBeGreaterThan(before);
});

import { test, expect } from '@playwright/test';
import { seeded } from './seed';

// Each star on the Firmament shows what it offers on hover or keyboard focus, before it is chosen.

test('a star shows its name, cost and offer on hover, and on focus', async ({ context }) => {
  const page = await seeded(context, (s: any) => { s.starlight = 5; s.starlightTotal = 5; });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Firmament' }).click();
  const tip = page.locator('.star-tip');
  await expect(tip).toHaveCount(0);
  const third = page.getByRole('button', { name: 'Third Wheel: 1 Starlight' });
  await third.hover();
  await expect(tip).toHaveCount(1);
  await expect(tip).toContainText('Third Wheel');
  await expect(tip).toContainText('1 ★');
  await expect(tip).toContainText('Begin every Night with the 3-gear already cut.');
  await expect(tip).toBeInViewport();
  await page.mouse.move(0, 0);
  await expect(tip).toHaveCount(0);
  await third.focus();
  await expect(tip).toContainText('Third Wheel');
  await page.keyboard.press('Tab');
  await expect(tip).toHaveCount(1);
  await expect(tip).not.toContainText('Third Wheel');
});

test('Buy cheapest lights every star the Starlight affords, cheapest first', async ({ context }) => {
  const page = await seeded(context, (s: any) => { s.starlight = 5; s.starlightTotal = 5; });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Firmament' }).click();
  const buy = page.getByRole('button', { name: 'Buy cheapest' });
  await buy.click();
  // Third Wheel (1), Fifth Wheel (2) and the first spring (2).
  for (const name of ['Third Wheel', 'Fifth Wheel']) await expect(page.getByRole('button', { name: `${name}: lit` })).toBeVisible();
  await expect(page.locator('.firmament-panel')).toContainText('3 lit; you hold 0 ★');
  await expect(buy).toBeDisabled();
});

// Precession pays for the Age's length at the rate of its brightest chord, and the Halls tab says so
// in numbers: the rate a day, how long the Age has run, and what Precession would pay now.
test('the Halls tab shows the Polestars an Age earns a day and what Precession pays now', async ({ context }) => {
  const page = await seeded(context, (s: any) => {
    s.nodes['a.pole'] = true;
    s.brightestAge = 40; // ((40 - 24) / 4)^1.5 = 8 Polestars a day
    s.ageTime = 12 * 3600;
    s.settings.offline = false;
  });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Halls' }).click();
  const panel = page.locator('.halls-panel');
  await expect(panel).toContainText('8.0 ✦ a day, over 12:0');
  await expect(panel.getByRole('button', { name: /Precess for 4 ✦/ })).toBeEnabled();
  await expect(panel).toContainText('Hall of Glass');
  await expect(panel).toContainText('5 ✦');
});

// Once The Pole is lit, Starlight has one more use: the Zenith, a star raised level after level.
test('the Zenith is raised as far as the Starlight goes, each level at four times the price', async ({ context }) => {
  const page = await seeded(context, (s: any) => {
    s.nodes['a.pole'] = true;
    s.starlight = 11000;
    s.starlightTotal = 11000;
    s.settings.offline = false;
  });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Firmament' }).click();
  const panel = page.locator('.firmament-panel');
  await expect(panel).toContainText('The Zenith, level 0. Each level makes every chord ×1.5 brighter outside a Vigil, and costs ×4 the last. It goes dark at Precession.');
  // 2,000 then 8,000: two levels, 1,000 left.
  await panel.getByRole('button', { name: /Raise for 2,?000 ★/ }).click();
  await expect(panel).toContainText('The Zenith, level 2.');
  await expect(panel).toContainText('you hold 1,000 ★');
  await expect(panel.getByRole('button', { name: /Raise for 32,?000 ★/ })).toBeDisabled();
});

test('the Zenith stays hidden until The Pole is lit', async ({ context }) => {
  const page = await seeded(context, (s: any) => { s.starlight = 7000; s.starlightTotal = 7000; });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Firmament' }).click();
  await expect(page.locator('.firmament-panel')).toContainText('you hold');
  await expect(page.locator('.firmament-panel')).not.toContainText('Zenith');
});

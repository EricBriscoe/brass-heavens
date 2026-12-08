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

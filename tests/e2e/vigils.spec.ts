import { test, expect } from '@playwright/test';
import { seeded } from './seed';

// A Vigil can be kept again at a harder goal. The Vigils tab shows the rank each one is at, what the
// next rank needs, and the standing rule for what a rank is worth.

test('the Vigils tab shows each Vigil’s rank and the goal of its next rank', async ({ context }) => {
  const page = await seeded(context, (s: any) => {
    s.nodes['a.vigil'] = true;
    s.vigilsDone = { three: true, fog: true };
    s.vigilRanks = { three: 2 };
    s.settings.offline = false;
  });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Vigils' }).click();
  const panel = page.locator('.vigils-panel');
  await expect(panel).toContainText('up to rank 5; each rank after the first adds 4% to the Polestars an Age earns');
  const vigil = (rule: string) => panel.getByRole('listitem').filter({ hasText: rule });
  const three = vigil('At most three spheres mounted.');
  await expect(three).toContainText('rank 2 of 5');
  await expect(three).toContainText('Kept: All mass ×5. Next rank: a chord of');
  await expect(three).toContainText('for Polestars +4%.');
  // Kept before ranks existed: rank 1.
  await expect(vigil('Tune by ear and eye.')).toContainText('rank 1 of 5');
  const lead = vigil('No mass upgrades.');
  await expect(lead).toContainText('Goal: a chord of');
  await expect(lead).not.toContainText('rank');
});

import { test, expect, type BrowserContext } from '@playwright/test';
import { seeded, threeSpheres, windMainspring } from './seed';

// Trying tunings on the Workbench: one click or key per period change, and each period in the list
// shows what it would ring with the other spheres in the draft, before it is chosen.

async function open(context: BrowserContext, ...more: ((s: any) => void)[]) {
  const page = await seeded(context, threeSpheres, ...more);
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Workbench' })).toBeVisible();
  return page;
}

test('a period steps with one click, or with the arrow keys', async ({ context }) => {
  const page = await open(context);
  const copper = page.getByRole('group', { name: 'Copper period' });
  const value = copper.locator('button.value');
  await expect(value).toHaveText('2');
  await copper.getByRole('button', { name: 'Longer' }).click();
  await expect(value).toHaveText('3');
  await value.focus();
  await page.keyboard.press('ArrowLeft');
  await expect(value).toHaveText('2');
  await page.keyboard.press('ArrowUp');
  await expect(value).toHaveText('3');
  await copper.getByRole('button', { name: 'Shorter' }).click();
  await copper.getByRole('button', { name: 'Shorter' }).click();
  await expect(value).toHaveText('1');
  await expect(copper.getByRole('button', { name: 'Shorter' })).toBeDisabled();
});

test('the period list shows what each period rings, and marks the live one', async ({ context }) => {
  const page = await open(context);
  await page.getByRole('group', { name: 'Copper period' }).locator('button.value').click();
  const list = page.getByRole('listbox', { name: 'Copper periods' });
  await expect(list.getByRole('option')).toHaveCount(6); // 1, 2, 3, 4, 6, 9
  await expect(list.getByRole('option', { name: '2, now, rings 3:2 with Tin, rings 2:1 with Iron', exact: true })).toBeVisible();
  await expect(list.getByRole('option', { name: '1, more income, rings 3:1 with Tin (new), rings 4:1 with Iron (new)', exact: true })).toBeVisible();
  await expect(list.getByRole('option', { name: '9, less income, rings 3:1 with Tin (new)', exact: true })).toBeVisible(); // not 9:4
  await expect(list.getByRole('option', { name: '2, now', exact: false })).toHaveAttribute('aria-selected', 'true');
  await expect(list).not.toContainText(/×|income/i);
});

test('each period in the list is green if it would raise the draft\'s income, red if it would lower it', async ({ context }) => {
  const page = await open(context);
  await page.getByRole('group', { name: 'Copper period' }).locator('button.value').click();
  const list = page.getByRole('listbox', { name: 'Copper periods' });
  const option = (p: string) => list.getByRole('option').filter({ has: page.locator('.p', { hasText: new RegExp(`^${p}$`) }) });
  await expect(option('1')).toHaveClass(/\bbetter\b/);
  await expect(option('9')).toHaveClass(/\bworse\b/);
  await expect(option('2')).not.toHaveClass(/\b(better|worse)\b/); // the draft's own period
  await expect(option('3')).not.toHaveClass(/\b(better|worse)\b/); // Tin's: a shared period cannot be engaged
  await expect(option('1').locator('.trend')).toHaveText('▲'); // not by colour alone
  await expect(option('9').locator('.trend')).toHaveText('▼');
  const green = await option('1').locator('.p').evaluate((e) => getComputedStyle(e).color);
  const red = await option('9').locator('.p').evaluate((e) => getComputedStyle(e).color);
  expect(green).not.toBe(red);
});

test('periods the draft could not be engaged with are greyed, but can still be chosen', async ({ context }) => {
  const page = await open(context);
  const copper = page.getByRole('group', { name: 'Copper period' });
  // Copper on 2; Tin is on 3 and Iron on 4.
  const longer = copper.getByRole('button', { name: 'Longer, cannot be engaged', exact: true });
  await expect(longer).toHaveClass(/\binvalid\b/);
  await expect(longer).toHaveAttribute('title', 'Cannot be engaged');
  await expect(copper.getByRole('button', { name: /^Shorter/ })).not.toHaveClass(/\binvalid\b/);
  await copper.locator('button.value').click();
  const list = page.getByRole('listbox', { name: 'Copper periods' });
  await expect(list.getByRole('option', { name: '3, cannot be engaged, rings 4:3 with Iron', exact: true })).toHaveClass(/\binvalid\b/);
  await expect(list.getByRole('option', { name: /^4, cannot be engaged/ })).toHaveClass(/\binvalid\b/);
  await expect(list.locator('li.invalid')).toHaveCount(2);
  // Still choosable: the draft then shares a period, and says so.
  await list.getByRole('option', { name: /^3,/ }).click();
  await expect(copper.locator('button.value')).toHaveText('3');
  await expect(page.locator('.workbench .reasons')).toContainText('Two spheres share period 3.');
});

test('the step buttons are green or red by what one step would do to the draft\'s income', async ({ context }) => {
  const page = await open(context);
  const copper = page.getByRole('group', { name: 'Copper period' });
  // Copper on 2: a step to 1 raises the draft's income; a step to 3 would share Tin's period.
  await expect(copper.getByRole('button', { name: 'Shorter, more income', exact: true })).toHaveClass(/\bbetter\b/);
  await expect(copper.getByRole('button', { name: 'Longer, cannot be engaged', exact: true })).not.toHaveClass(/\b(better|worse)\b/);
  // Iron on 4: a step to 6, a free period, does change it.
  const iron = page.getByRole('group', { name: 'Iron period' });
  await expect(iron.getByRole('button', { name: /^Longer, (more|less) income$/ })).toHaveClass(/\b(better|worse)\b/);
  await expect(copper.getByRole('button', { name: 'Shorter, more income', exact: true })).toHaveAttribute('title', 'More income');
});

test('the list picks with the keyboard and closes with Escape, back on the period', async ({ context }) => {
  const page = await open(context);
  const copper = page.getByRole('group', { name: 'Copper period' });
  const value = copper.locator('button.value');
  await value.focus();
  await page.keyboard.press('Enter');
  const list = page.getByRole('listbox', { name: 'Copper periods' });
  await expect(list).toBeVisible();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(list).toBeHidden();
  await expect(value).toHaveText('3');
  await expect(value).toBeFocused();
  await page.keyboard.press(' ');
  await expect(list).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(list).toBeHidden();
  await expect(value).toBeFocused();
  await expect(value).toHaveText('3');
});

test('gears are shown, not clicked', async ({ context }) => {
  const page = await open(context);
  const bench = page.locator('aside[aria-labelledby="wb-title"]');
  await expect(bench.getByRole('button', { name: /Gear slot/ })).toHaveCount(0);
  const iron = bench.locator('li', { has: page.getByRole('group', { name: 'Iron period' }) });
  await expect(iron.locator('.gears-line')).toHaveText('= 2·2');
  const copper = bench.locator('li', { has: page.getByRole('group', { name: 'Copper period' }) });
  await expect(copper.locator('.gears-line')).toHaveCount(0);
});

// Tin's draft period is 5, whose gear is not cut: it steps to the nearest cut period either side.
const notCut = (s: any) => { s.halls[0].spheres[1].draftGears = [5, 1]; };
for (const [button, to] of [['Shorter', '4'], ['Longer', '6']]) {
  test(`a period whose gear is not cut steps ${button.toLowerCase()} to ${to}`, async ({ context }) => {
    const page = await open(context, notCut);
    const tin = page.getByRole('group', { name: 'Tin period' });
    await expect(tin.locator('button.value')).toHaveText('5');
    await tin.getByRole('button', { name: button }).click();
    await expect(tin.locator('button.value')).toHaveText(to);
  });
}

test('a sphere unmounted in the draft keeps its picker, and others stop ringing with it', async ({ context }) => {
  const page = await open(context);
  await page.getByRole('checkbox', { name: /Iron/ }).uncheck();
  await page.getByRole('group', { name: 'Iron period' }).locator('button.value').click();
  await expect(page.getByRole('listbox', { name: 'Iron periods' }).getByRole('option', { name: /^6, rings 3:1 with Copper \(new\), rings 2:1 with Tin$/ })).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByRole('group', { name: 'Copper period' }).locator('button.value').click();
  await expect(page.getByRole('listbox', { name: 'Copper periods' }).getByRole('option', { name: '2, now, rings 3:2 with Tin', exact: true })).toBeVisible();
});

test('a click outside closes the list', async ({ context }) => {
  const page = await open(context);
  const value = page.getByRole('group', { name: 'Copper period' }).locator('button.value');
  await value.click();
  await expect(page.getByRole('listbox', { name: 'Copper periods' })).toBeVisible();
  await page.getByRole('heading', { name: 'Workbench' }).click();
  await expect(page.getByRole('listbox', { name: 'Copper periods' })).toBeHidden();
  await expect(value).toHaveText('2');
});

test('in the Fog the list shows periods but not what they ring', async ({ context }) => {
  const page = await open(context, (s: any) => { s.vigil = 'fog'; });
  await page.getByRole('group', { name: 'Copper period' }).locator('button.value').click();
  const list = page.getByRole('listbox', { name: 'Copper periods' });
  await expect(list.getByRole('option')).toHaveCount(6);
  await expect(list.getByRole('option', { name: '2, now', exact: true })).toBeVisible();
  await expect(list.getByRole('option', { name: '1', exact: true })).toBeVisible();
  await expect(list).not.toContainText(/\d:\d|new/);
  await expect(page.locator('.picker .better, .picker .worse')).toHaveCount(0);
});

test('an unmounted sphere’s list is drawn solid, above the rows below it', async ({ context }) => {
  const page = await open(context);
  for (const name of [/Copper/, /Tin/]) await page.getByRole('checkbox', { name }).uncheck();
  await page.getByRole('group', { name: 'Copper period' }).locator('button.value').click();
  const list = page.getByRole('listbox', { name: 'Copper periods' });
  await expect(list).toBeVisible();
  const opacity = await list.evaluate((el) => {
    let o = 1;
    for (let e: Element | null = el; e; e = e.parentElement) o *= Number(getComputedStyle(e).opacity);
    return o;
  });
  expect(opacity).toBe(1);
  const covered = await list.evaluate((el) =>
    [...el.querySelectorAll('li')].filter((li) => {
      const r = li.getBoundingClientRect();
      return !el.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
    }).length,
  );
  expect(covered).toBe(0);
});

// Safari does not focus a button when it is clicked, so the list must not rely on focus to close.
test('the list closes from its number and from a click outside @webkit', async ({ page }) => {
  await page.route('**/api/ingest', (r) => r.fulfill({ status: 200, body: '{"ok":true}' }));
  await page.goto('/');
  await page.getByRole('button', { name: 'That’s fine' }).click();
  await windMainspring(page);
  await page.getByRole('button', { name: 'Not now' }).click();
  const value = page.getByRole('group', { name: 'Copper period' }).locator('button.value');
  const list = page.getByRole('listbox', { name: 'Copper periods' });
  await value.click();
  await expect(list).toBeVisible();
  await value.click();
  await expect(list).toBeHidden();
  await value.click();
  await expect(list).toBeVisible();
  await page.getByRole('heading', { name: 'Workbench' }).click();
  await expect(list).toBeHidden();
});

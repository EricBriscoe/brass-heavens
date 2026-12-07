import { test, expect } from '@playwright/test';

test('offline: the game registers its service worker even when it starts after the page has loaded', async ({ page }) => {
  // A slow device: the Wasm finishes instantiating well after the window's load event.
  await page.addInitScript(() => {
    const later = <T,>(p: Promise<T>) => p.then((v) => new Promise<T>((done) => setTimeout(() => done(v), 1500)));
    const { instantiate, instantiateStreaming } = WebAssembly;
    WebAssembly.instantiateStreaming = (...a: Parameters<typeof instantiateStreaming>) => later(instantiateStreaming(...a));
    WebAssembly.instantiate = ((...a: Parameters<typeof instantiate>) => later(instantiate(...a))) as typeof instantiate;
  });
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Turn the crank' })).toBeVisible();
  const registered = await page.evaluate(() =>
    Promise.race([
      navigator.serviceWorker.ready.then(() => true),
      new Promise<boolean>((done) => setTimeout(() => done(false), 10_000)),
    ]),
  );
  expect(registered).toBe(true);
});

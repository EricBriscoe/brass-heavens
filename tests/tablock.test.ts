import { describe, it, expect } from 'vitest';
import { createTabLock } from '../src/app/tablock';

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

describe('tab lock', () => {
  it('a second tab learns the game runs elsewhere, and can take over', async () => {
    let aLost = 0, bLost = 0;
    const a = createTabLock('bh-test-1', () => aLost++);
    await wait(30);
    const b = createTabLock('bh-test-1', () => bLost++);
    await wait(60);
    expect(bLost).toBe(1);
    expect(a.active).toBe(true);
    expect(b.active).toBe(false);
    b.take();
    await wait(60);
    expect(aLost).toBe(1);
    expect(a.active).toBe(false);
    expect(b.active).toBe(true);
    a.close();
    b.close();
  });
  it('a lone tab stays active', async () => {
    let lost = 0;
    const a = createTabLock('bh-test-2', () => lost++);
    await wait(60);
    expect(lost).toBe(0);
    expect(a.active).toBe(true);
    a.close();
  });
});

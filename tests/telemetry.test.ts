import { describe, it, expect } from 'vitest';
import { createRecorder, type Rec } from '../src/app/telemetry';

function harness(opts: { fail?: number; cap?: number } = {}) {
  let t = 1000;
  let failures = opts.fail ?? 0;
  const bodies: string[] = [];
  const stored: { recs: Rec[] } = { recs: [] };
  const r = createRecorder({
    send: async (body) => {
      if (failures > 0) { failures--; return false; }
      bodies.push(body);
      return true;
    },
    now: () => t,
    store: { load: () => stored.recs, save: (recs) => (stored.recs = recs) },
    meta: () => ({ player: 'p1', session: 's1', build: 'test' }),
    maxBatchBytes: opts.cap ?? 200_000,
  });
  return { r, bodies, stored, advance: (ms: number) => (t += ms) };
}
const sent = (bodies: string[]) => bodies.flatMap((b) => JSON.parse(b).recs as Rec[]);

describe('playtest recorder', () => {
  it('splits batches under the size cap and delivers everything in order', async () => {
    const { r, bodies } = harness({ cap: 120_000 });
    const big = 'x'.repeat(50_000);
    for (let i = 0; i < 10; i++) r.record('snap', { n: i, big }, i);
    for (let k = 0; k < 10 && r.queued > 0; k++) await r.flush();
    expect(bodies.length).toBeGreaterThan(3);
    for (const b of bodies) expect(new TextEncoder().encode(b).length).toBeLessThanOrEqual(120_000);
    expect(sent(bodies).map((x) => (x.d as { n: number }).n)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
  });

  it('keeps records after a failed send and retries after a backoff', async () => {
    const { r, bodies, advance } = harness({ fail: 1 });
    r.record('act', { c: 'crank' }, 1);
    await r.flush();
    expect(bodies.length).toBe(0);
    expect(r.queued).toBe(1);
    await r.flush(); // still backing off
    expect(bodies.length).toBe(0);
    advance(60_000);
    await r.flush();
    expect(sent(bodies)).toHaveLength(1);
    expect(r.queued).toBe(0);
  });

  it('sends nothing while disabled, and forgets what was queued', async () => {
    const { r, bodies } = harness();
    r.record('act', { c: 'crank' }, 1);
    r.enabled = false;
    r.record('act', { c: 'crank' }, 2);
    await r.flush();
    expect(bodies).toHaveLength(0);
    expect(r.queued).toBe(0);
  });

  it('drops a single record too big to ever send, and says so', async () => {
    const { r, bodies } = harness({ cap: 10_000 });
    r.record('snap', { big: 'x'.repeat(20_000) }, 1);
    r.record('act', { c: 'crank' }, 2);
    await r.flush();
    const kinds = sent(bodies).map((x) => x.k);
    expect(kinds).toEqual(['dropped', 'act']);
  });

  it('keeps unsent records across a page close and sends them next time', async () => {
    const h1 = harness({ fail: 99 });
    h1.r.record('act', { c: 'engage' }, 5);
    h1.r.persist();
    expect(h1.stored.recs).toHaveLength(1);
    const { r, bodies } = harness();
    // A new recorder in the next session loads the same store.
    const r2 = createRecorder({
      send: async (b) => (bodies.push(b), true), now: () => 0,
      store: { load: () => h1.stored.recs, save: () => {} }, meta: () => ({ player: 'p1', session: 's2', build: 'test' }),
    });
    void r;
    await r2.flush();
    expect(sent(bodies).map((x) => x.k)).toEqual(['act']);
  });
});

describe('playtest recorder limits (security review)', () => {
  it('sends at most 500 records per batch', async () => {
    const { r, bodies } = harness();
    for (let i = 0; i < 1200; i++) r.record('act', { c: 'crank' }, i);
    await r.flush();
    expect(JSON.parse(bodies[0]).recs.length).toBeLessThanOrEqual(500);
  });
  it('settled() waits for a send already in flight', async () => {
    let release!: () => void;
    const gate = new Promise<void>((res) => (release = res));
    let done = false;
    const r = createRecorder({
      send: async () => { await gate; done = true; return true; },
      now: () => 0,
      store: { load: () => [], save: () => {} },
      meta: () => ({ player: 'p1', session: 's1', build: 'test' }),
    });
    r.record('act', {}, 0);
    void r.flush();
    const settled = r.settled().then(() => done);
    release();
    expect(await settled).toBe(true);
  });
});

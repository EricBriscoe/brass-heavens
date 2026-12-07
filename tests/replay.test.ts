import { describe, it, expect } from 'vitest';
import Decimal from 'break_infinity.js';
import { newGame, type GameState } from '../src/engine/state';
import { applyCommand, type Command } from '../src/engine/commands';
import { advanceTime } from '../src/engine/advance';
import { autoBuy } from '../src/engine/automation';
import { exportString, importString } from '../src/engine/save';
import { actsFrom, buildTimeline, Replayer, type SnapRow, type EventRow } from '../src/admin/replay';
import { funnel } from '../src/admin/funnel';

/** Play a short opening the way the game does, logging acts and taking snapshots like the recorder. */
function playOpening() {
  const s = newGame(5);
  const events: EventRow[] = [];
  const snaps: (SnapRow & { save: string })[] = [];
  let n = 0, at = 1_800_000_000_000;
  const act = (cmd: Command) => {
    expect(applyCommand(s, cmd)).toBe(true);
    events.push({ id: `x.${++n}`, session_id: 'x', kind: 'act', at: at++, gt: s.clock, data: JSON.stringify({ ...cmd, src: 'player' }) });
  };
  const run = (sec: number) => { for (let t = 0; t < sec; t += 0.25) advanceTime(s, 0.25, { onSegment: autoBuy }); at += sec * 1000; };
  const snap = (reason: string) => snaps.push({ id: `x.${++n}`, at: at++, gt: s.clock, reason, save: exportString(s) });
  snap('session start');
  act({ c: 'crank', n: 16 });
  act({ c: 'buy', item: { kind: 'mainspring' } });
  run(130);
  snap('periodic');
  act({ c: 'buy', item: { kind: 'sphere', hall: 0, sphere: 1 } });
  act({ c: 'setDraftPeriod', h: 0, i: 1, p: 2 });
  act({ c: 'engage' });
  run(40.5);
  events.push({ id: `x.${++n}`, session_id: 'x', kind: 'ui', at: at++, gt: s.clock, data: '{"what":"tab"}' });
  return { s, events, snaps };
}

const loader = (snaps: (SnapRow & { save: string })[]) => async (id: string): Promise<GameState> => importString(snaps.find((x) => x.id === id)!.save);

describe('replay', () => {
  it('reads only well-formed act records, in order', () => {
    const acts = actsFrom([
      { id: 'a.2', session_id: 'a', kind: 'act', at: 2, gt: 5, data: '{"c":"engage","src":"player"}' },
      { id: 'a.1', session_id: 'a', kind: 'act', at: 1, gt: 1, data: '{"c":"crank","n":3,"moved":3}' },
      { id: 'a.3', session_id: 'a', kind: 'act', at: 3, gt: 6, data: '{"c":"nonsense"}' },
      { id: 'a.4', session_id: 'a', kind: 'ui', at: 4, gt: 7, data: '{"what":"tab"}' },
      { id: 'a.5', session_id: 'a', kind: 'act', at: 5, gt: 8, data: 'not json' },
    ]);
    expect(acts.map((a) => a.cmd)).toEqual([{ c: 'crank', n: 3 }, { c: 'engage' }]);
  });

  it('re-simulates from a snapshot to the same state the player reached', async () => {
    const { s, events, snaps } = playOpening();
    const tl = buildTimeline(snaps, events);
    expect(tl.segments).toHaveLength(2);
    const r = new Replayer(tl, loader(snaps));
    await r.seek(tl.end);
    expect(r.state!.beat).toBe(s.beat);
    expect(r.state!.halls[0].spheres[1].mounted).toBe(true);
    expect(r.state!.lumen.sub(s.lumen).abs().div(s.lumen).toNumber()).toBeLessThan(1e-9);
  });

  it('seeks backwards and forwards, and plays forward across a snapshot by resyncing to it', async () => {
    const { events, snaps } = playOpening();
    const tl = buildTimeline(snaps, events);
    const r = new Replayer(tl, loader(snaps));
    await r.seek(10);
    expect(r.state!.works.mainspring).toBe(true);
    expect(r.state!.clock).toBeCloseTo(10, 6);
    await r.seek(1);
    expect(r.state!.clock).toBeCloseTo(1, 6);
    await r.step(200); // crosses the 'periodic' snapshot
    expect(r.state!.clock).toBeCloseTo(Math.min(201, tl.end), 6);
    expect(r.resyncs).toBeGreaterThanOrEqual(1);
    expect(Math.abs(r.lastDrift ?? 1)).toBeLessThan(1e-6); // the replay matched the snapshot it resynced to
  });

  it('keeps a game that was reset or imported as its own stretch of the timeline', () => {
    const tl = buildTimeline(
      [
        { id: 's1', at: 1, gt: 0, reason: 'session start' },
        { id: 's2', at: 2, gt: 500, reason: 'periodic' },
        { id: 's3', at: 3, gt: 0, reason: 'state replaced' },
      ],
      [{ id: 'a', session_id: 'x', kind: 'act', at: 4, gt: 30, data: '{"c":"engage"}' }],
    );
    expect(tl.segments.map((x) => [x.start, x.span])).toEqual([[0, 500], [500, 0], [500, 30]]);
    expect(tl.end).toBe(530);
  });
});

describe('milestone funnel', () => {
  it('counts who reached each milestone and the median play time, leaving out ones reached before recording', () => {
    const players = [{ id: 'a' }, { id: 'b' }, { id: 'c' }, { id: 'd' }];
    const m = (p: string, id: string, play: number, late = false) => ({ player_id: p, data: JSON.stringify({ id, play, ...(late ? { late } : {}) }) });
    const rows = funnel(players, [m('a', 'res1', 120), m('b', 'res1', 240), m('c', 'res1', 600), m('d', 'res1', 10, true), m('a', 'prime3', 480)]);
    const res1 = rows.find((r) => r.id === 'res1')!;
    expect(res1.reached).toBe(4);
    expect(res1.share).toBe(1);
    expect(res1.medianMin).toBe(4); // 120, 240, 600 s → 240 s
    expect(res1.target).toBe('2–4 min');
    const p3 = rows.find((r) => r.id === 'prime3')!;
    expect(p3.reached).toBe(1);
    expect(p3.share).toBe(0.25);
    expect(rows.find((r) => r.id === 'ended')!.reached).toBe(0);
  });
});

describe('replay positions', () => {
  it('places a logged record on the replay axis by the stretch it belongs to', async () => {
    const { posOf } = await import('../src/admin/replay');
    const tl = buildTimeline(
      [
        { id: 's1', at: 10, gt: 0, reason: 'session start' },
        { id: 's2', at: 20, gt: 300, reason: 'periodic' },
        { id: 's3', at: 30, gt: 0, reason: 'state replaced' },
      ],
      [
        { id: 'u', session_id: 'x', kind: 'ui', at: 25, gt: 310, data: '{}' },
        { id: 'a', session_id: 'x', kind: 'act', at: 40, gt: 30, data: '{"c":"engage"}' },
      ],
    );
    expect(posOf(tl, 15, 120)).toBe(120);
    expect(posOf(tl, 25, 310)).toBe(310);
    expect(posOf(tl, 40, 30)).toBe(340);
    expect(posOf(tl, 5, 0)).toBe(0); // before the first snapshot: the start
  });
});

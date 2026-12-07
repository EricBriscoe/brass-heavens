/**
 * Replays a player's game from their save snapshots and logged commands. The engine is deterministic,
 * so between snapshots the replay re-simulates the real game; at each snapshot it resyncs to the saved
 * state and records how far the re-simulation had drifted.
 */
import type { GameState } from '../engine/state';
import { applyCommand, parseCommand, type Command } from '../engine/commands';
import { advanceTime } from '../engine/advance';
import { autoBuy } from '../engine/automation';

export interface SnapRow { id: string; at: number; gt: number; reason: string; night?: number; age?: number; play?: number }
export interface EventRow { id: string; session_id: string; kind: string; at: number; gt: number; data: string | null }
export interface Act { id: string; at: number; gt: number; cmd: Command; src: string }

/** One stretch of play that starts at a snapshot. `start` is its place on the replay axis (game seconds). */
export interface Segment { snap: SnapRow; start: number; span: number; acts: Act[] }
export interface Timeline { segments: Segment[]; end: number }

const byTime = <T extends { at: number; id: string }>(a: T, b: T) => a.at - b.at || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0);

/** Well-formed commands from 'act' records, in the order they happened. */
export function actsFrom(events: EventRow[]): Act[] {
  const out: Act[] = [];
  for (const e of [...events].sort(byTime)) {
    if (e.kind !== 'act' || !e.data) continue;
    let d: Record<string, unknown>;
    try {
      d = JSON.parse(e.data);
    } catch {
      continue;
    }
    const cmd = parseCommand(d);
    if (cmd) out.push({ id: e.id, at: e.at, gt: e.gt, cmd, src: String(d.src ?? 'player') });
  }
  return out;
}

export function buildTimeline(snaps: SnapRow[], events: EventRow[]): Timeline {
  const ss = [...snaps].sort(byTime);
  const acts = actsFrom(events);
  const evs = [...events].sort(byTime);
  const segments: Segment[] = [];
  let start = 0;
  ss.forEach((snap, k) => {
    const next = ss[k + 1];
    const inSeg = <T extends { at: number }>(x: T) => x.at >= snap.at && (!next || x.at < next.at);
    const mine = acts.filter(inSeg);
    let span: number;
    if (next && next.gt >= snap.gt) span = next.gt - snap.gt;
    else {
      // The last stretch, or one that ended in a reset or import: it runs to its last record.
      const tail = evs.filter(inSeg).reduce((m, e) => Math.max(m, e.gt), snap.gt);
      span = Math.max(0, tail - snap.gt);
    }
    segments.push({ snap, start, span, acts: mine });
    start += span;
  });
  return { segments, end: start };
}

/** Where a record (wall time `at`, game clock `gt`) sits on the replay axis. */
export function posOf(tl: Timeline, at: number, gt: number): number {
  let seg: Segment | null = null;
  for (const s of tl.segments) if (s.snap.at <= at) seg = s;
  if (!seg) return 0;
  return seg.start + Math.max(0, Math.min(seg.span, gt - seg.snap.gt));
}

export class Replayer {
  state: GameState | null = null;
  pos = 0;
  resyncs = 0;
  /** Lumen (log10) the re-simulation was off by at the last resync; ~0 means the replay is faithful. */
  lastDrift: number | null = null;
  private seg = -1;
  private nextAct = 0;

  constructor(
    readonly tl: Timeline,
    private load: (snapId: string) => Promise<GameState>,
  ) {}

  get segment(): Segment | null {
    return this.tl.segments[this.seg] ?? null;
  }

  private segAt(pos: number): number {
    let k = 0;
    for (let i = 0; i < this.tl.segments.length; i++) if (this.tl.segments[i].start <= pos) k = i;
    return k;
  }

  private run(dt: number): void {
    if (dt > 1e-9) advanceTime(this.state!, dt, { onSegment: autoBuy, segmentSec: Math.max(1, dt / 2000) });
  }

  /** Re-simulate within the current segment up to game clock `gt`, applying its commands on the way. */
  private advanceTo(gt: number): void {
    const seg = this.segment!;
    while (this.nextAct < seg.acts.length && seg.acts[this.nextAct].gt <= gt + 1e-9) {
      const a = seg.acts[this.nextAct++];
      this.run(a.gt - this.state!.clock);
      applyCommand(this.state!, a.cmd);
    }
    this.run(gt - this.state!.clock);
  }

  private async enter(k: number): Promise<void> {
    this.seg = k;
    this.nextAct = 0;
    this.state = await this.load(this.tl.segments[k].snap.id);
  }

  async seek(pos: number): Promise<void> {
    if (!this.tl.segments.length) return;
    pos = Math.max(0, Math.min(this.tl.end, pos));
    const k = this.segAt(pos);
    await this.enter(k);
    const seg = this.segment!;
    this.advanceTo(seg.snap.gt + (pos - seg.start));
    this.pos = pos;
  }

  /** Play forward by `d` seconds of game time, resyncing at each snapshot crossed. */
  async step(d: number): Promise<void> {
    if (!this.state) return this.seek(this.pos + d);
    const target = Math.min(this.tl.end, this.pos + d);
    while (this.segment && target > this.segment.start + this.segment.span && this.seg + 1 < this.tl.segments.length) {
      const seg = this.segment;
      this.advanceTo(seg.snap.gt + seg.span);
      const replayed = this.state;
      await this.enter(this.seg + 1);
      if (this.segment!.snap.gt >= seg.snap.gt) {
        this.lastDrift = replayed.lumen.add(1).log10() - this.state.lumen.add(1).log10();
        this.resyncs++;
      }
    }
    const seg = this.segment!;
    this.advanceTo(seg.snap.gt + (target - seg.start));
    this.pos = target;
  }
}

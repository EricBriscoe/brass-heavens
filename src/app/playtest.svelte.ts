/**
 * Playtest recording: sends this player's commands, events, metrics and save snapshots to the
 * game's own server so the maker can review and replay them. Players see a notice and can opt out.
 */
import { G } from './game.svelte';
import { createRecorder, type Rec } from './telemetry';
import { exportString } from '../engine/save';
import { tempo } from '../engine/derived';
import { ALL_RES } from '../engine/resonance';
import { rateLog } from './ui';
import { MILESTONES } from './milestones';
import type { Command } from '../engine/commands';

const PLAYER_KEY = 'brass-heavens/player';
const NAME_KEY = 'brass-heavens/player-name';
const REC_KEY = 'brass-heavens/recording';
const QUEUE_KEY = 'brass-heavens/telemetry-queue';
const NOTICE_KEY = 'brass-heavens/notice-seen';
const SNAP_EVERY_PLAY_SEC = 300;
const METRIC_EVERY_MS = 30_000;
const FLUSH_EVERY_MS = 10_000;
const SNAP_AFTER = new Set(['dawn', 'precess', 'startVigil', 'buyHall', 'buyAxiom']);

const ls = {
  get: (k: string) => {
    try { return localStorage.getItem(k); } catch { return null; }
  },
  set: (k: string, v: string) => {
    try { localStorage.setItem(k, v); } catch { /* full or blocked */ }
  },
};
const rid = () => (crypto.randomUUID?.() ?? Math.random().toString(36).slice(2) + Date.now().toString(36)).replace(/[^\w-]/g, '');

function device(): Record<string, string | number | boolean> {
  const ua = navigator.userAgent;
  const browser = /Edg\//.test(ua) ? 'Edge' : /Firefox\//.test(ua) ? 'Firefox' : /Chrome\//.test(ua) ? 'Chrome' : /Safari\//.test(ua) ? 'Safari' : 'Other';
  return { browser, mobile: matchMedia('(pointer: coarse)').matches, w: innerWidth, h: innerHeight, dpr: devicePixelRatio || 1 };
}

class Playtest {
  enabled = $state(ls.get(REC_KEY) !== 'off');
  name = $state(ls.get(NAME_KEY) ?? '');
  noticeSeen = $state(!!ls.get(NOTICE_KEY));
  readonly player: string;
  readonly session = rid();
  private rec;
  private lastSnapPlay = -Infinity;
  private lastEngageSnap = -Infinity;
  private frames = 0;
  private lastS = G.s;
  private started = false;

  constructor() {
    let p = ls.get(PLAYER_KEY);
    if (!p || !/^[\w-]{8,64}$/.test(p)) {
      p = rid();
      ls.set(PLAYER_KEY, p);
    }
    this.player = p;
    this.rec = createRecorder({
      send: async (body) => {
        const r = await fetch('/api/ingest', { method: 'POST', body, headers: { 'content-type': 'application/json' }, keepalive: body.length < 60_000 });
        // A batch the server will never accept is dropped rather than retried forever.
        return r.ok || r.status === 400 || r.status === 413;
      },
      now: () => Date.now(),
      store: {
        load: () => {
          try { return JSON.parse(ls.get(QUEUE_KEY) ?? '[]') as Rec[]; } catch { return []; }
        },
        save: (recs) => ls.set(QUEUE_KEY, JSON.stringify(recs)),
      },
      meta: () => ({ player: this.player, session: this.session, build: __BUILD__, name: this.name.trim() || undefined, device: device() }),
    });
    this.rec.enabled = this.enabled;
  }

  /** Begin recording (after the game has loaded and caught up). Not called in sandbox mode. */
  start(): void {
    if (this.started) return;
    this.started = true;
    G.onCommand = (cmd, src) => this.command(cmd, src);
    G.onError = (e, where) => this.error(e, where);
    G.onFlag = (what, data) => this.record('flag', { what, ...data });
    G.on((e) => {
      if (e.t === 'gc' || e.t === 'syzygy') return; // counted in metrics instead
      this.record('ev', e);
    });
    this.record('session', { build: __BUILD__, device: device(), referrer: document.referrer ? new URL(document.referrer).host : '' });
    this.snapshot('session start');
    this.checkMilestones(true);
    const countFrames = () => {
      this.frames++;
      requestAnimationFrame(countFrames);
    };
    requestAnimationFrame(countFrames);
    setInterval(() => this.metric(), METRIC_EVERY_MS);
    setInterval(() => {
      this.tick();
      void this.rec.flush();
    }, FLUSH_EVERY_MS);
    document.addEventListener('visibilitychange', () => {
      if (document.hidden) {
        this.record('ui', { what: 'hidden' });
        this.rec.persist();
        void this.rec.flush();
      } else this.record('ui', { what: 'visible' });
    });
    addEventListener('pagehide', () => this.rec.persist());
  }

  private lastCrank = G.crankGov.stats();
  /** Crank presses since the last metric: accepted, dropped by the rate cap or a slip, and script-made. */
  private crankDelta() {
    const now = G.crankGov.stats();
    const d = { presses: now.presses - this.lastCrank.presses, dropped: now.dropped - this.lastCrank.dropped, ignored: now.ignored - this.lastCrank.ignored, slips: now.slips - this.lastCrank.slips };
    this.lastCrank = now;
    return d.presses ? d : undefined;
  }

  private gt(): number {
    return G.s.clock;
  }

  record(k: string, d: unknown): void {
    this.rec.record(k, d, this.gt());
  }

  ui(what: string, data: Record<string, unknown> = {}): void {
    this.record('ui', { what, ...data });
  }

  private command(cmd: Command, src: 'player' | 'auto'): void {
    this.record('act', { ...cmd, src });
    if (SNAP_AFTER.has(cmd.c)) this.snapshot(cmd.c);
    else if (cmd.c === 'engage' && Date.now() - this.lastEngageSnap > 60_000) {
      this.lastEngageSnap = Date.now();
      this.snapshot('engage');
    }
    this.checkMilestones();
  }

  private error(e: unknown, where: string): void {
    const err = e instanceof Error ? e : new Error(String(e));
    this.record('err', { where, msg: String(err.message).slice(0, 500), stack: String(err.stack ?? '').slice(0, 2000), build: __BUILD__ });
  }

  snapshot(reason: string): void {
    if (!this.rec.enabled) return;
    const s = G.s;
    this.lastSnapPlay = s.stats.playSeconds;
    this.record('snap', { reason, save: exportString(s), night: s.night, age: s.age, play: Math.round(s.stats.playSeconds) });
  }

  private metric(): void {
    const s = G.s;
    const fps = this.frames / (METRIC_EVERY_MS / 1000);
    this.frames = 0;
    this.record('metric', {
      lumen: +s.lumen.log10().toFixed(3),
      rate: +rateLog(s).toFixed(3),
      tempo: +tempo(s).toFixed(2),
      night: s.night,
      age: s.age,
      bright: Number.isFinite(s.brightest) ? +s.brightest.toFixed(2) : null,
      star: s.starlight,
      starTotal: s.starlightTotal,
      pole: s.polestars,
      codex: ALL_RES.filter((r) => s.codex[r.key]?.discovered).length,
      nodes: Object.keys(s.nodes).length,
      halls: s.halls.filter((h) => h.owned).length,
      vigil: s.vigil,
      play: Math.round(s.stats.playSeconds),
      gcs: s.stats.gcs,
      syzygies: s.stats.syzygies,
      fps: Math.round(fps),
      crank: this.crankDelta(),
      hidden: document.hidden,
    });
  }

  /** Periodic: snapshots on play time, replaced states, milestones. */
  private tick(): void {
    const s = G.s;
    if (s !== this.lastS) {
      this.lastS = s;
      this.snapshot('state replaced');
    } else if (s.stats.playSeconds - this.lastSnapPlay >= SNAP_EVERY_PLAY_SEC) this.snapshot('periodic');
    this.checkMilestones();
  }

  /** `late`: reached before recording began, so its time is unknown. */
  private checkMilestones(late = false): void {
    const s = G.s;
    for (const m of MILESTONES) {
      const flag = `m:${m.id}`;
      if (s.flags[flag] || !m.when(s)) continue;
      s.flags[flag] = true;
      this.record('milestone', { id: m.id, play: Math.round(s.stats.playSeconds), night: s.night, age: s.age, ...(late ? { late: true } : {}) });
    }
  }

  acknowledge(record: boolean): void {
    this.noticeSeen = true;
    ls.set(NOTICE_KEY, '1');
    this.setEnabled(record);
    this.ui('notice', { record });
  }

  setEnabled(on: boolean): void {
    if (on === this.enabled) return;
    if (!on) this.ui('recording off');
    void this.rec.flush();
    this.enabled = on;
    ls.set(REC_KEY, on ? 'on' : 'off');
    this.rec.enabled = on;
    if (on) {
      this.ui('recording on');
      this.snapshot('recording on');
    }
  }

  setName(name: string): void {
    this.name = name.slice(0, 40);
    ls.set(NAME_KEY, this.name);
  }

  /** Ask the server to delete everything recorded for this player, and stop recording. */
  async forget(): Promise<boolean> {
    this.setEnabled(false);
    try {
      const r = await fetch('/api/forget', { method: 'POST', body: JSON.stringify({ player: this.player }), headers: { 'content-type': 'application/json' } });
      return r.ok;
    } catch {
      return false;
    }
  }
}

export const playtest = new Playtest();

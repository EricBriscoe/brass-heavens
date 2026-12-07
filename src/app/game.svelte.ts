import { newGame, type GameState, type GameEvent } from '../engine/state';
import { serialize, deserialize, exportString, importString } from '../engine/save';
import { advanceTime, catchUp, crank, newReport, type AdvanceReport } from '../engine/advance';
import { autoBuy, cometCatch } from '../engine/automation';
import { buildSearchInput, tuningSignature } from '../engine/harmonist';
import { canDawn, dawnGain } from '../engine/prestige';
import { has } from '../engine/derived';
import { ECON } from '../engine/content/economy';
import { invalidate } from '../engine/cache';
import { createTabLock, type TabLock } from './tablock';
import { applyCommand, type Command } from '../engine/commands';
import { searchInWorker } from './harmonistClient';
import { setNotation } from './format';
import { announce } from './ui';
import '../engine/journalHooks';

const KEY = 'brass-heavens/save';
const BACKUP_KEYS = ['brass-heavens/backup-1', 'brass-heavens/backup-2', 'brass-heavens/backup-3'];
const AUTOSAVE_MS = 15000;
const UI_MS = 100;
const OFFLINE_GAP_SEC = 60;

export type Almanac = AdvanceReport & { awaySec: number; capped: boolean };
export interface Toast { id: number; until: number; text: string; kind: 'discover' | 'level' | 'journal' | 'info' | 'vigil' | 'comet' }
export type Listener = (e: GameEvent) => void;

function loadSave(): { s: GameState; recovered: string | null } {
  const tryKey = (k: string): GameState | null => {
    try {
      const str = localStorage.getItem(k);
      return str ? deserialize(str) : null;
    } catch {
      return null;
    }
  };
  const main = localStorage.getItem(KEY);
  const s = tryKey(KEY);
  if (s) return { s, recovered: null };
  for (const k of BACKUP_KEYS) {
    const b = tryKey(k);
    if (b) {
      if (main) localStorage.setItem('brass-heavens/damaged', main);
      return { s: b, recovered: 'Your save was damaged, so the newest backup was loaded. The damaged copy was kept aside.' };
    }
  }
  if (main) localStorage.setItem('brass-heavens/damaged', main);
  return { s: newGame((Math.random() * 2 ** 32) >>> 0), recovered: main ? 'Your save could not be read and no backup worked, so a new orrery was started. The damaged copy was kept aside.' : null };
}

class Game {
  s: GameState;
  view = $state.raw<{ s: GameState; n: number }>(null as never);
  almanac = $state.raw<Almanac | null>(null);
  toasts = $state<Toast[]>([]);
  otherTab = $state(false);
  harmonistBusy = $state(false);
  hall = $state(0);
  message = $state<string | null>(null);
  /** Per-frame listeners (render flashes, audio). */
  private listeners: Listener[] = [];
  private last = 0;
  private lastUi = 0;
  private lastSave = 0;
  private lastAuto = 0;
  private toastId = 1;
  private lastToastAnnounce = -1e9;
  /** True while keyboard focus is inside the toast region: nothing auto-dismisses. */
  toastsHeld = false;
  /** True while a modal dialog is open: toasts wait instead of expiring unseen. */
  toastsSuppressed = false;
  private journalBurst = 0;
  private lastJournalToast = -1e9;
  private lock: TabLock | null = null;
  private harmonySig = '';
  private saveCount = 0;
  /** Called once per game frame with the beats that just passed (audio). */
  onFrame: ((b0: number, b1: number, dt: number) => void) | null = null;

  constructor() {
    const { s, recovered } = loadSave();
    this.s = s;
    this.view = { s, n: 0 };
    if (recovered) this.message = recovered;
    setNotation(s.settings.notation);
  }

  bump(): void {
    this.view = { s: this.s, n: this.view.n + 1 };
  }

  on(l: Listener): () => void {
    this.listeners.push(l);
    return () => (this.listeners = this.listeners.filter((x) => x !== l));
  }

  start(): void {
    this.lock = createTabLock('brass-heavens', () => {
      this.save();
      this.otherTab = true;
    });
    const gap = this.s.savedAt ? (Date.now() - this.s.savedAt) / 1000 : 0;
    if (gap > 5) this.catchUp(gap);
    this.last = performance.now();
    const loop = (now: number) => {
      this.frame(now);
      requestAnimationFrame(loop);
    };
    requestAnimationFrame(loop);
    // Background tabs get no animation frames; keep a slow heartbeat so saves stay fresh.
    setInterval(() => {
      if (document.hidden) this.frame(performance.now());
    }, 1000);
    document.addEventListener('visibilitychange', () => {
      if (document.hidden) this.save();
    });
    addEventListener('pagehide', () => this.save());
  }

  takeOver(): void {
    this.lock?.take();
    setTimeout(() => {
      const { s } = loadSave();
      this.s = s;
      this.otherTab = false;
      this.last = performance.now();
      const gap = (Date.now() - s.savedAt) / 1000;
      if (gap > 5) this.catchUp(gap);
      this.bump();
    }, 200);
  }

  private catchUp(gapSec: number): void {
    const rep = catchUp(this.s, gapSec, autoBuy);
    if (gapSec >= OFFLINE_GAP_SEC && rep.seconds > 0) this.almanac = { ...rep, awaySec: gapSec, capped: rep.seconds < gapSec - 1 };
    this.s.events = this.s.events.filter((e) => e.t === 'journal' || e.t === 'ended' || e.t === 'dawnOpen' || e.t === 'vigil');
  }

  frame(now: number): void {
    if (this.otherTab) return;
    const dt = Math.max(0, (now - this.last) / 1000);
    this.last = now;
    const b0 = this.s.beat;
    if (dt > OFFLINE_GAP_SEC) this.catchUp(dt);
    else if (dt > 0) advanceTime(this.s, dt, { onSegment: autoBuy });
    if (this.s.beat > b0) this.onFrame?.(b0, this.s.beat, dt);
    if (now - this.lastAuto > 250) {
      this.lastAuto = now;
      this.foreground();
    }
    this.drain();
    this.pruneToasts(now);
    if (now - this.lastUi > UI_MS) {
      this.lastUi = now;
      this.bump();
    }
    if (now - this.lastSave > AUTOSAVE_MS) {
      this.lastSave = now;
      this.save();
    }
  }

  private foreground(): void {
    const s = this.s;
    if (cometCatch(s)) this.onCommand?.({ c: 'engage' }, 'auto');
    if (has(s, 'a.dawn') && s.auto.dawn && canDawn(s) && dawnGain(s) >= Math.max(1, s.auto.dawnMinStarlight)) {
      const g = dawnGain(s);
      this.do({ c: 'dawn' }, 'auto');
      this.toast(`Auto-Dawn: +${g} Starlight`, 'info');
    }
    if (has(s, 'a.harm3') && s.auto.harmonist && !this.harmonistBusy) {
      const sig = tuningSignature(s);
      if (sig !== this.harmonySig) {
        this.harmonySig = sig;
        void this.harmonize(ECON.harmonistBudget[3], s.auto.harmonistGoal, 600, true);
      }
    }
  }

  /** Ask the Harmonist for every owned Hall; optionally engage at the next Grand Conjunction. */
  async harmonize(budget: number, goal: 'income' | 'bright', maxCycleSec: number, autoEngage = false, onlyHall?: number): Promise<void> {
    this.harmonistBusy = true;
    try {
      const halls = this.s.halls.map((h, i) => i).filter((i) => this.s.halls[i].owned && (onlyHall === undefined || i === onlyHall));
      for (const h of halls) {
        const inp = buildSearchInput(this.s, h, goal, maxCycleSec);
        if (!inp.logMasses.length) continue;
        const r = await searchInWorker(inp, budget, (this.s.seed ^ (this.s.night * 131 + h)) >>> 0);
        if (r.score > -Infinity && r.periods.length === inp.logMasses.length)
          this.do({ c: 'applyPeriods', h, idx: inp.sphereIdx!, periods: r.periods }, autoEngage ? 'auto' : 'player');
      }
      if (autoEngage) this.do({ c: 'queueEngage', on: true }, 'auto');
    } finally {
      this.harmonistBusy = false;
      this.bump();
    }
  }

  private drain(): void {
    const ev = this.s.events;
    if (!ev.length) return;
    this.s.events = [];
    for (const e of ev) {
      for (const l of this.listeners) l(e);
    }
  }

  toast(text: string, kind: Toast['kind'] = 'info'): void {
    const now = performance.now();
    const life = kind === 'journal' ? 9000 : 6000;
    if (now - this.lastToastAnnounce > 10000) {
      this.lastToastAnnounce = now;
      announce(text);
    }
    const prev = this.toasts[this.toasts.length - 1];
    if (kind === 'journal' && prev?.kind === 'journal' && now - this.lastJournalToast < 3000) {
      this.journalBurst++;
      this.lastJournalToast = now;
      this.toasts = [...this.toasts.slice(0, -1), { ...prev, until: now + life, text: `${this.journalBurst} new journal pages. Open the Journal to read them.` }];
      return;
    }
    if (kind === 'journal') {
      this.journalBurst = 1;
      this.lastJournalToast = now;
    }
    this.toasts = [...this.toasts.slice(-2), { id: this.toastId++, until: now + life, text, kind }];
  }

  private pruneToasts(now: number): void {
    if (!this.toasts.length) return;
    if (this.toastsHeld || this.toastsSuppressed) {
      // Keep them until focus leaves or the dialog closes, then give them two more seconds.
      for (const t of this.toasts) if (t.until < now + 2000) t.until = now + 2000;
      return;
    }
    if (this.toasts.some((t) => t.until <= now)) this.toasts = this.toasts.filter((t) => t.until > now);
  }

  crank(): void {
    crank(this.s);
    this.drain();
    this.bump();
  }

  /** Listeners for applied commands (the playtest recorder). */
  onCommand: ((cmd: Command, src: 'player' | 'auto') => void) | null = null;

  /** Apply a player command, then refresh the UI. Returns whether it took effect. */
  do(cmd: Command, src: 'player' | 'auto' = 'player'): boolean {
    const ok = applyCommand(this.s, cmd);
    if (ok) this.onCommand?.(cmd, src);
    this.drain();
    this.bump();
    return ok;
  }

  /** Run a non-gameplay change (settings), then refresh the UI. */
  act<T>(f: (s: GameState) => T): T {
    const r = f(this.s);
    invalidate(this.s);
    this.drain();
    this.bump();
    return r;
  }

  save(): void {
    if (this.otherTab) return;
    try {
      this.s.savedAt = Date.now();
      const str = serialize(this.s);
      if (this.saveCount++ % 8 === 0) {
        for (let i = BACKUP_KEYS.length - 1; i > 0; i--) {
          const prev = localStorage.getItem(BACKUP_KEYS[i - 1]);
          if (prev) localStorage.setItem(BACKUP_KEYS[i], prev);
        }
        localStorage.setItem(BACKUP_KEYS[0], str);
      }
      localStorage.setItem(KEY, str);
    } catch (err) {
      this.message = `The game could not be saved: ${(err as Error).message}`;
    }
  }

  exportSave(): string {
    this.save();
    return exportString(this.s);
  }

  /** Replace the game with an imported save. Throws (leaving the game untouched) if the string is bad. */
  importSave(str: string): void {
    const s = importString(str);
    this.s = s;
    setNotation(s.settings.notation);
    this.save();
    this.bump();
  }

  hardReset(): void {
    this.s = newGame((Math.random() * 2 ** 32) >>> 0);
    for (const k of [KEY, ...BACKUP_KEYS]) localStorage.removeItem(k);
    this.save();
    this.bump();
  }

  dismissAlmanac(): void {
    this.almanac = null;
  }
}

export const G = new Game();
export { newReport };

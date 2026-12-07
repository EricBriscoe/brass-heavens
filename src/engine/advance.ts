import Decimal from 'break_infinity.js';
import type { GameState } from './state';
import { live, exactSyzygyCounts } from './live';
import { payoutOver, brightestIn } from './tuning';
import { logAdd, multiplesIn, popcount } from './math';
import { ECON } from './content/economy';
import { levelFromInsight, RES_BY_KEY } from './resonance';
import { invalidate } from './cache';
import { cometMult, cometsOn, cometWindowSec, hasAxiom, insightMult, limit, offlineCapSec, tempo } from './derived';
import { normalizeComets, cometInterval } from './comets';
import { engage, vigilBroken } from './actions';
import { afterSegment, pushEvent } from './milestones';

export interface AdvanceReport {
  seconds: number;
  beats: number;
  lumenLog: number;
  gcs: number;
  syzygies: number;
  comets: number;
  cometsCaught: number;
  discoveries: string[];
  levels: number;
  segments: number;
}

export function newReport(): AdvanceReport {
  return { seconds: 0, beats: 0, lumenLog: -Infinity, gcs: 0, syzygies: 0, comets: 0, cometsCaught: 0, discoveries: [], levels: 0, segments: 0 };
}

export function decFromLog(l: number): Decimal {
  if (l === -Infinity || Number.isNaN(l)) return new Decimal(0);
  const e = Math.floor(l);
  return Decimal.fromMantissaExponent(10 ** (l - e), e);
}

const WRAP_AT = 2 ** 50;

/** Advance the machine by whole beats from the current Epoch beat. */
export function advanceBeats(s: GameState, beats: number, comet = false, rep: AdvanceReport = newReport()): void {
  if (beats <= 0) return;
  const L = live(s);
  const b0 = s.beat;
  const b1 = b0 + beats;
  const pays = !(s.vigil === 'comet' && !comet);
  const logCm = Math.log10(cometMult(s));
  const im = insightMult(s);
  const gained = new Map<string, number>();
  const gain = (k: string, v: number) => gained.set(k, (gained.get(k) ?? 0) + v);
  let pay = -Infinity;
  let bright = -Infinity;

  for (const hl of L.halls) {
    const c = hl.c;
    if (pays) pay = logAdd(pay, payoutOver(c, b0, b1, comet));
    const br = brightestIn(c, b0, b1, comet);
    if (br > bright) bright = br;
    const gcs = multiplesIn(c.fullL, b0, b1);
    if (gcs) {
      s.stats.gcs += gcs;
      rep.gcs += gcs;
      pushEvent(s, { t: 'gc', hall: hl.hall, log: c.logFull + (comet ? logCm : 0) });
      if (comet) s.cometHit = true;
      if (!s.flags.dawnOpen && c.n >= 6 && c.logFull + (comet ? logCm : 0) >= ECON.firstDawnLog) {
        s.flags.dawnOpen = true;
        pushEvent(s, { t: 'dawnOpen' });
      }
    }
    for (const p of c.pairs) {
      const k = multiplesIn(p.lcm, b0, b1);
      if (k) gain(p.key, p.lcm * k * im);
    }
  }

  const z = L.syz;
  if (z) {
    const ex = exactSyzygyCounts(z, b0, b1);
    const full = z.LH.length - 1;
    const sym = hasAxiom(s, 'sympathy') ? 3 : 1;
    for (let H = 1; H <= full; H++) {
      if (popcount(H) < 2 || ex[H] <= 0) continue;
      if (pays && z.cLog[H] > -Infinity) pay = logAdd(pay, z.cLog[H] + Math.log10(ex[H]) + (comet ? logCm : 0));
      const ub = z.uLog[H] + (comet ? logCm : 0);
      if (ub > bright) bright = ub;
      s.stats.syzygies += ex[H];
      rep.syzygies += ex[H];
      pushEvent(s, { t: 'syzygy', halls: H, log: ub });
      for (const k of z.uKeys[H]) gain(k, z.LH[H] * ex[H] * im * sym);
      if (H === full && z.act.length === 4 && limit(s) === 16 && z.uKeys[H].length === RES_BY_KEY.size && !s.ended) {
        s.ended = true;
        pushEvent(s, { t: 'ended' });
      }
    }
  }

  if (pay > -Infinity) {
    const d = decFromLog(pay);
    s.lumen = s.lumen.add(d);
    s.lumenNight = s.lumenNight.add(d);
    s.stats.lumenTotal = s.stats.lumenTotal.add(d);
    rep.lumenLog = logAdd(rep.lumenLog, pay);
  }
  for (const [key, g] of gained) {
    let r = s.codex[key];
    if (!r) r = s.codex[key] = { insight: 0, discovered: false };
    const before = levelFromInsight(r.insight);
    r.insight += g;
    if (!r.discovered) {
      r.discovered = true;
      rep.discoveries.push(key);
      pushEvent(s, { t: 'discover', key });
    }
    const after = levelFromInsight(r.insight);
    if (after > before) {
      rep.levels += after - before;
      pushEvent(s, { t: 'level', key, level: after });
      invalidate(s);
    }
  }
  if (bright > s.brightest) s.brightest = bright;
  if (s.vigil && bright > s.vigilBest && !vigilBroken(s)) s.vigilBest = bright;
  if (bright > s.brightestAge) s.brightestAge = bright;
  if (bright > s.brightestEver) s.brightestEver = bright;
  s.beat = b1;
  s.stats.beats += beats;
  rep.beats += beats;
  if (s.beat >= WRAP_AT && L.allL !== Infinity) s.beat %= L.allL;
}

/**
 * n turns of the crank, each one beat (spec 5.1, amended: after the Mainspring it can only run 2 s
 * ahead of the spring). Every turn is counted; returns how many moved the machine.
 */
export function crank(s: GameState, n = 1): number {
  if (!(n >= 1)) return 0;
  s.stats.crankClicks += n;
  const t = tempo(s);
  let beats = n;
  if (t > 0) {
    const maxLead = Math.max(1, Math.ceil(t * ECON.crankLeadSec));
    beats = Math.max(0, Math.min(n, maxLead - s.crankLead));
    s.crankLead += beats;
  }
  if (!beats) return 0;
  const inComet = cometsOn(s) && s.cometAt >= 0 && s.clock >= s.cometAt && s.clock < s.cometAt + cometWindowSec(s);
  advanceBeats(s, beats, inComet);
  afterSegment(s);
  return beats;
}

export interface AdvanceOpts {
  offline?: boolean;
  /** Longest single segment in seconds. */
  segmentSec?: number;
  /** Called after every segment (automation). */
  onSegment?: (s: GameState) => void;
}

export function advanceTime(s: GameState, seconds: number, opts: AdvanceOpts = {}, rep: AdvanceReport = newReport()): AdvanceReport {
  let remaining = seconds;
  let guard = 0;
  while (remaining > 1e-12 && guard++ < 1e6) {
    const t = tempo(s);
    let dt = Math.min(remaining, opts.segmentSec ?? Infinity);
    let inComet = false;
    const comets = cometsOn(s);
    if (comets) {
      normalizeComets(s);
      const w = cometWindowSec(s);
      if (s.clock < s.cometAt) dt = Math.min(dt, s.cometAt - s.clock);
      else {
        inComet = true;
        dt = Math.min(dt, s.cometAt + w - s.clock);
      }
    }
    let engageNow = false;
    let forced = -1;
    if (s.queuedEngage && t > 0) {
      const EL = live(s).engageL;
      if (EL !== Infinity) {
        const target = (Math.floor(s.beat / EL) + 1) * EL;
        const need = target - s.beat + s.crankLead;
        const tNeed = Math.max(0, (need - s.beatFrac) / t);
        if (tNeed <= dt) {
          dt = tNeed;
          engageNow = true;
          forced = need;
        }
      }
    }
    let spring = 0;
    if (t > 0) {
      if (forced >= 0) {
        spring = forced;
        s.beatFrac = 0;
      } else {
        const x = s.beatFrac + dt * t;
        spring = Math.floor(x + 1e-9);
        s.beatFrac = Math.max(0, x - spring);
      }
    }
    const repay = Math.min(s.crankLead, spring);
    s.crankLead -= repay;
    advanceBeats(s, spring - repay, inComet, rep);
    s.clock += dt;
    s.nightTime += dt;
    if (!opts.offline) s.stats.playSeconds += dt;
    remaining -= dt;
    rep.seconds += dt;
    rep.segments++;
    if (inComet && s.clock >= s.cometAt + cometWindowSec(s) - 1e-9) {
      rep.comets++;
      if (s.cometHit) {
        rep.cometsCaught++;
        s.stats.comets++;
      }
      pushEvent(s, { t: 'comet', caught: s.cometHit });
      s.cometHit = false;
      s.cometIndex++;
      s.cometAt += cometInterval(s, s.cometIndex);
    }
    if (engageNow && !engage(s)) s.queuedEngage = false;
    afterSegment(s);
    opts.onSegment?.(s);
  }
  return rep;
}

/** Catch up after the page was closed or hidden (capped by the mainspring). */
export function catchUp(s: GameState, gapSec: number, onSegment?: (s: GameState) => void): AdvanceReport {
  if (!s.settings.offline || !(gapSec > 0)) return newReport();
  const sec = Math.min(gapSec, offlineCapSec(s));
  // Automation recompiles tunings when it buys, so run it on a coarser clock than the segments.
  const every = sec / 199;
  let last = -Infinity;
  const hook = onSegment && ((st: GameState) => {
    if (st.clock - last < every) return;
    last = st.clock;
    onSegment(st);
  });
  return advanceTime(s, sec, { offline: true, segmentSec: Math.max(1, sec / 2000), onSegment: hook });
}

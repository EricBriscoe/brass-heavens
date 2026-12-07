import type { GameState } from './state';
import { versionOf } from './cache';
import { compileOrrery, chordValue, type Compiled } from './tuning';
import { lcmSafe, popcount } from './math';
import { HALLS } from './content/halls';
import { cometMult, has, limit, logG, logGlobal, logMass, period, strength } from './derived';

export interface HallLive { hall: number; idx: number[]; c: Compiled }

export interface SyzData {
  /** Active Hall index for each bit. */
  act: number[];
  /** lcm of the Grand Conjunction intervals per subset of active Halls. */
  LH: Float64Array;
  /** log10 of the union chord, and of the correction max(0, union − Σ GC). */
  uLog: Float64Array;
  cLog: Float64Array;
  uKeys: string[][];
}

export interface Live {
  version: number;
  halls: HallLive[];
  syz: SyzData | null;
  /** Beat interval that "Engage at next Grand Conjunction" waits for. */
  engageL: number;
  /** lcm over every active Hall. */
  allL: number;
}

const cache = new WeakMap<GameState, Live>();

export function compileHall(s: GameState, h: number, useDraft = false): HallLive | null {
  const hs = s.halls[h];
  if (!hs.owned) return null;
  const idx = hs.spheres.map((x, i) => (x.owned && (useDraft ? x.draftMounted : x.mounted) ? i : -1)).filter((i) => i >= 0);
  if (!idx.length) return null;
  const c = compileOrrery({
    periods: idx.map((i) => period(useDraft ? hs.spheres[i].draftGears : hs.spheres[i].gears)),
    logMasses: idx.map((i) => logMass(s, h, i)),
    strength: (k) => strength(s, k, h),
    limit: limit(s),
    logG: logG(s, h),
    jetOnly: HALLS[h].jetOnly,
    cometMult: cometMult(s),
    overtones: has(s, 'l.overtones'),
  });
  return { hall: h, idx, c };
}

export function buildSyzygy(s: GameState, halls: HallLive[]): SyzData | null {
  const m = halls.length;
  if (m < 2) return null;
  const size = 1 << m;
  const LH = new Float64Array(size);
  const uLog = new Float64Array(size).fill(-Infinity);
  const cLog = new Float64Array(size).fill(-Infinity);
  const uKeys: string[][] = Array.from({ length: size }, () => []);
  LH[0] = 1;
  for (let H = 1; H < size; H++) {
    const hi = 31 - Math.clz32(H);
    LH[H] = lcmSafe(LH[H ^ (1 << hi)], halls[hi].c.fullL);
    if (popcount(H) < 2) continue;
    const ps: number[] = [];
    const lm: number[] = [];
    let sumGC = 0;
    let ref = -Infinity;
    for (let k = 0; k < m; k++) if (H & (1 << k)) ref = Math.max(ref, halls[k].c.logFull);
    for (let k = 0; k < m; k++) {
      if (!(H & (1 << k))) continue;
      const hl = halls[k];
      sumGC += 10 ** (hl.c.logFull - ref);
      const gc = HALLS[hl.hall].gcMult;
      hl.idx.forEach((i, j) => {
        ps.push(hl.c.periods[j]);
        lm.push(logMass(s, hl.hall, i) + (gc ? Math.log10(gc) : 0));
      });
    }
    const u = chordValue({ periods: ps, logMasses: lm, strength: (k) => strength(s, k, -1), limit: limit(s), logG: logGlobal(s), overtones: has(s, 'l.overtones') });
    uLog[H] = u.log;
    uKeys[H] = u.keys;
    const diff = 10 ** (u.log - ref) - sumGC;
    if (diff > 1e-12 * sumGC) cLog[H] = ref + Math.log10(diff);
  }
  return { act: halls.map((x) => x.hall), LH, uLog, cLog, uKeys };
}

export function live(s: GameState): Live {
  const v = versionOf(s);
  const hit = cache.get(s);
  if (hit && hit.version === v) return hit;
  const halls = [0, 1, 2, 3].map((h) => compileHall(s, h)).filter((x): x is HallLive => !!x);
  const syz = buildSyzygy(s, halls);
  let allL = 1;
  for (const h of halls) allL = lcmSafe(allL, h.c.fullL);
  let engageL = allL;
  if (!(engageL <= 1e12)) {
    const fin = halls.map((h) => h.c.fullL).filter((x) => x <= 1e12);
    engageL = fin.length ? Math.max(...fin) : Infinity;
  }
  const out: Live = { version: v, halls, syz, engageL, allL };
  cache.set(s, out);
  return out;
}

/** Number of beats in (b0, b1] on which exactly the Halls in H (bitmask over syz.act) reach their Grand Conjunction. */
export function exactSyzygyCounts(z: SyzData, b0: number, b1: number): Float64Array {
  const size = z.LH.length;
  const m = 31 - Math.clz32(size);
  const cnt = new Float64Array(size);
  for (let H = 1; H < size; H++) cnt[H] = z.LH[H] === Infinity ? 0 : Math.floor(b1 / z.LH[H]) - Math.floor(b0 / z.LH[H]);
  // superset Möbius: exact(H) = Σ_{T ⊇ H} (−1)^{|T|−|H|} cnt(T)
  for (let i = 0; i < m; i++)
    for (let H = 0; H < size; H++) if (!(H & (1 << i))) cnt[H] -= cnt[H | (1 << i)];
  return cnt;
}

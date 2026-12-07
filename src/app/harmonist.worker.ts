/// <reference lib="webworker" />
import { searchTuning, type SearchInput } from '../engine/harmonist';
import { mulberry32 } from '../engine/math';

export interface HarmonistRequest { id: number; input: SearchInput; budget: number; seed: number }
export interface HarmonistResponse { id: number; periods: number[]; score: number; evals: number; ms: number }

self.onmessage = (e: MessageEvent<HarmonistRequest>) => {
  const t0 = performance.now();
  const { id, input, budget, seed } = e.data;
  const r = searchTuning(input, budget, mulberry32(seed));
  (self as unknown as Worker).postMessage({ id, periods: r.periods, score: r.score, evals: r.evals, ms: performance.now() - t0 } satisfies HarmonistResponse);
};

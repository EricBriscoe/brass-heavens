import type { SearchInput } from '../engine/harmonist';
import type { HarmonistRequest, HarmonistResponse } from './harmonist.worker';

let worker: Worker | null = null;
let nextId = 1;
const pending = new Map<number, (r: HarmonistResponse) => void>();

function getWorker(): Worker {
  if (!worker) {
    worker = new Worker(new URL('./harmonist.worker.ts', import.meta.url), { type: 'module' });
    worker.onmessage = (e: MessageEvent<HarmonistResponse>) => {
      pending.get(e.data.id)?.(e.data);
      pending.delete(e.data.id);
    };
  }
  return worker;
}

/** Run a tuning search off the main thread. */
export function searchInWorker(input: SearchInput, budget: number, seed: number): Promise<HarmonistResponse> {
  const id = nextId++;
  return new Promise((resolve) => {
    pending.set(id, resolve);
    getWorker().postMessage({ id, input, budget, seed } satisfies HarmonistRequest);
  });
}

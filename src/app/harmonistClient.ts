import type { SearchInput } from '../engine/harmonist';
import type { HarmonistRequest, HarmonistResponse } from './harmonist.worker';

const TIMEOUT_MS = 30_000;
let worker: Worker | null = null;
let nextId = 1;
const pending = new Map<number, { resolve: (r: HarmonistResponse) => void; reject: (e: Error) => void; timer: ReturnType<typeof setTimeout> }>();

function failAll(msg: string): void {
  for (const [id, p] of pending) {
    clearTimeout(p.timer);
    p.reject(new Error(msg));
    pending.delete(id);
  }
  worker?.terminate();
  worker = null; // the next request starts a fresh worker
}

function getWorker(): Worker {
  if (!worker) {
    worker = new Worker(new URL('./harmonist.worker.ts', import.meta.url), { type: 'module' });
    worker.onmessage = (e: MessageEvent<HarmonistResponse>) => {
      const p = pending.get(e.data.id);
      if (!p) return;
      clearTimeout(p.timer);
      pending.delete(e.data.id);
      p.resolve(e.data);
    };
    worker.onerror = () => failAll('The Harmonist could not start. Reload the page to fetch the latest version.');
    worker.onmessageerror = () => failAll('The Harmonist sent an unreadable answer.');
  }
  return worker;
}

/** Run a tuning search off the main thread. Rejects if the worker fails or takes over 30 s. */
export function searchInWorker(input: SearchInput, budget: number, seed: number): Promise<HarmonistResponse> {
  const id = nextId++;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => failAll('The Harmonist took too long and was stopped.'), TIMEOUT_MS);
    pending.set(id, { resolve, reject, timer });
    getWorker().postMessage({ id, input, budget, seed } satisfies HarmonistRequest);
  });
}

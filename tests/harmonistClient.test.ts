import { describe, it, expect } from 'vitest';

describe('review #8: a failed Harmonist worker does not hang', () => {
  it('rejects when the worker cannot load', async () => {
    class BrokenWorker {
      onmessage: ((e: MessageEvent) => void) | null = null;
      onerror: ((e: Event) => void) | null = null;
      constructor() { setTimeout(() => this.onerror?.(new Event('error')), 5); }
      postMessage() {}
      terminate() {}
    }
    (globalThis as unknown as { Worker: unknown }).Worker = BrokenWorker;
    const { searchInWorker } = await import('../src/app/harmonistClient');
    await expect(searchInWorker({} as never, 10, 1)).rejects.toThrow();
  });
});

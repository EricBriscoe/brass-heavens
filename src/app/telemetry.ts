/** Playtest recorder: queues records, sends them in size-capped batches, retries, and survives page closes. */

export interface Rec {
  /** Unique id (session + counter), so a record sent twice is stored once. */
  i: string;
  /** Kind: act, ev, metric, snap, ui, err, session, dropped … */
  k: string;
  /** Wall-clock ms. */
  at: number;
  /** Game clock (s.clock, seconds; includes offline catch-up) when recorded: the replay timeline. */
  gt: number;
  d?: unknown;
}

export interface Meta { player: string; session: string; build: string; name?: string; device?: Record<string, unknown> }

export interface RecorderOpts {
  /** POST one batch; resolve true when the server accepted it. */
  send: (body: string) => Promise<boolean>;
  now: () => number;
  store: { load: () => Rec[]; save: (recs: Rec[]) => void };
  meta: () => Meta;
  maxBatchBytes?: number;
  maxQueueBytes?: number;
}

export interface Recorder {
  enabled: boolean;
  readonly queued: number;
  record(k: string, d: unknown, gt: number): void;
  flush(): Promise<void>;
  /** Resolves once no send is in flight (so a delete can follow the last upload). */
  settled(): Promise<void>;
  /** Write unsent records to storage (call on page hide). */
  persist(): void;
}

/** The server takes at most this many records per batch (worker/schema.ts MAX_RECS). */
export const MAX_BATCH_RECS = 500;

const enc = new TextEncoder();
const bytes = (x: unknown) => enc.encode(JSON.stringify(x)).length;

export function createRecorder(o: RecorderOpts): Recorder {
  const maxBatch = o.maxBatchBytes ?? 200_000;
  const maxQueue = o.maxQueueBytes ?? 2_000_000;
  let queue: { r: Rec; n: number }[] = [];
  let queueBytes = 0;
  let enabled = true;
  let sending = false;
  let inflight: Promise<unknown> = Promise.resolve();
  let fails = 0;
  let nextTry = 0;
  let seq = 0;

  const push = (r: Rec) => {
    const n = bytes(r) + 1;
    queue.push({ r, n });
    queueBytes += n;
    while (queueBytes > maxQueue && queue.length > 1) queueBytes -= queue.shift()!.n;
  };
  try {
    for (const r of o.store.load() ?? []) push(r);
    o.store.save([]);
  } catch {
    /* storage unavailable */
  }

  return {
    get enabled() {
      return enabled;
    },
    set enabled(v: boolean) {
      enabled = v;
      if (!v) {
        queue = [];
        queueBytes = 0;
        try { o.store.save([]); } catch { /* ignore */ }
      }
    },
    get queued() {
      return queue.length;
    },
    record(k, d, gt) {
      if (!enabled) return;
      push({ i: `${o.meta().session}.${++seq}`, k, at: o.now(), gt: Math.round(gt * 10) / 10, d });
    },
    async flush() {
      if (!enabled || sending || !queue.length || o.now() < nextTry) return;
      const head = bytes({ v: 1, ...o.meta(), recs: [] });
      const batch: Rec[] = [];
      let size = head;
      let taken = 0;
      while (taken < queue.length) {
        const q = queue[taken];
        if (q.n + head > maxBatch) {
          // Too big to ever send: replace it with a note.
          queue[taken] = { r: { i: q.r.i, k: 'dropped', at: q.r.at, gt: q.r.gt, d: { kind: q.r.k, bytes: q.n } }, n: 100 };
          continue;
        }
        if (size + q.n > maxBatch || batch.length >= MAX_BATCH_RECS) break;
        batch.push(q.r);
        size += q.n;
        taken++;
      }
      if (!batch.length) return;
      sending = true;
      let ok = false;
      try {
        const p = o.send(JSON.stringify({ v: 1, ...o.meta(), recs: batch }));
        inflight = p.catch(() => {});
        ok = await p;
      } catch {
        ok = false;
      }
      sending = false;
      if (ok) {
        for (let i = 0; i < taken; i++) queueBytes -= queue[i].n;
        queue = queue.slice(taken);
        fails = 0;
        nextTry = 0;
      } else {
        fails++;
        nextTry = o.now() + Math.min(60_000, 2000 * 2 ** (fails - 1));
      }
    },
    settled() {
      return inflight.then(() => {});
    },
    persist() {
      if (!enabled) return;
      try {
        o.store.save(queue.map((q) => q.r));
      } catch {
        /* quota: drop */
      }
    },
  };
}

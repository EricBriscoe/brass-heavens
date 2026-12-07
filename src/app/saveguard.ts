/**
 * Guards the save against a stale tab. Every save stamps a marker "<tab>.<n>". A tab may write only
 * while the marker is still the one it last saw; if another tab has saved since, this tab is stale.
 */
export interface SaveGuard {
  /** Adopt the current save as ours (after loading it from storage). */
  claim(): void;
  canWrite(): boolean;
  /** Call right after writing the save. */
  wrote(): void;
}

type Store = Pick<Storage, 'getItem' | 'setItem'>;

export function createSaveGuard(store: Store, key: string, tab: string): SaveGuard {
  let seen: string | null = null;
  let n = 0;
  const read = () => {
    try {
      return store.getItem(key);
    } catch {
      return null;
    }
  };
  return {
    claim() {
      seen = read();
    },
    canWrite() {
      return read() === seen;
    },
    wrote() {
      seen = `${tab}.${++n}`;
      try {
        store.setItem(key, seen);
      } catch {
        /* storage full: the save itself will report it */
      }
    },
  };
}

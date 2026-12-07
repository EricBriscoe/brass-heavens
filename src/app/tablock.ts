export interface TabLock {
  readonly active: boolean;
  /** Ask other tabs to stop; this tab becomes the active one. */
  take(): void;
  close(): void;
}

/**
 * Only one tab may run (and save) the game. A new tab says hello; a running tab answers,
 * and the newcomer stays passive until the player chooses to take over.
 */
export function createTabLock(channel: string, onLost: () => void, onTakenBack?: () => void): TabLock {
  const id = Math.random().toString(36).slice(2);
  let active = true;
  const ch = typeof BroadcastChannel !== 'undefined' ? new BroadcastChannel(channel) : null;
  const lose = () => {
    if (!active) return;
    active = false;
    onLost();
  };
  if (ch) {
    ch.onmessage = (e: MessageEvent<{ t: string; id: string }>) => {
      const m = e.data;
      if (!m || m.id === id) return;
      if (m.t === 'hello' && active) ch.postMessage({ t: 'here', id });
      else if (m.t === 'here') lose();
      else if (m.t === 'take') lose();
    };
    ch.postMessage({ t: 'hello', id });
  }
  return {
    get active() {
      return active;
    },
    take() {
      active = true;
      ch?.postMessage({ t: 'take', id });
      onTakenBack?.();
    },
    close() {
      ch?.close();
    },
  };
}

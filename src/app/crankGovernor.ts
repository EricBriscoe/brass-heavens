/**
 * Turns raw crank presses into turns. Spamming is welcome; machines are not:
 *  - clicks made by scripts (untrusted events) are ignored;
 *  - a token bucket allows a burst of 30 and then 20 turns a second, about the fastest a hand can go;
 *  - presses at machine-regular intervals (30 fast intervals that vary by under 3%) make the crank
 *    slip for 4 seconds. Human tapping varies far more than that.
 * Accepted presses are pooled and handed over once a frame as one batched command.
 */
export interface GovernorOpts {
  ratePerSec?: number;
  burst?: number;
  /** Intervals examined for regularity. */
  window?: number;
  /** Intervals longer than this (ms) are not "fast" and reset the regularity check. */
  fastMs?: number;
  /** Coefficient of variation below which a run of fast presses is machine-made. */
  minCv?: number;
  slipMs?: number;
  onSlip?: (x: { cv: number; meanMs: number }) => void;
}

export type PressResult = 'ok' | 'dropped' | 'slipping' | 'ignored';

export interface GovernorStats {
  presses: number;
  accepted: number;
  dropped: number;
  ignored: number;
  slips: number;
}

export function createCrankGovernor(o: GovernorOpts = {}) {
  const rate = o.ratePerSec ?? 20;
  const burst = o.burst ?? 30;
  const window = o.window ?? 30;
  const fastMs = o.fastMs ?? 250;
  const minCv = o.minCv ?? 0.03;
  const slipMs = o.slipMs ?? 4000;
  let tokens = burst;
  let lastRefill = -Infinity;
  let lastPress = -Infinity;
  let slipUntil = -Infinity;
  let pending = 0;
  let intervals: number[] = [];
  const st: GovernorStats = { presses: 0, accepted: 0, dropped: 0, ignored: 0, slips: 0 };

  function regular(): { cv: number; meanMs: number } | null {
    if (intervals.length < window) return null;
    const mean = intervals.reduce((a, b) => a + b, 0) / intervals.length;
    const sd = Math.sqrt(intervals.reduce((a, b) => a + (b - mean) ** 2, 0) / intervals.length);
    const cv = mean > 0 ? sd / mean : 0;
    return cv < minCv ? { cv, meanMs: mean } : null;
  }

  return {
    /** A press at time t (ms, any monotonic clock). `trusted` is Event.isTrusted. */
    press(t: number, trusted: boolean): PressResult {
      st.presses++;
      if (!trusted) {
        st.ignored++;
        return 'ignored';
      }
      if (lastRefill > -Infinity) tokens = Math.min(burst, tokens + ((t - lastRefill) / 1000) * rate);
      lastRefill = t;
      const gap = t - lastPress;
      lastPress = t;
      if (t < slipUntil) {
        st.dropped++;
        return 'slipping';
      }
      if (gap <= fastMs) {
        intervals.push(gap);
        if (intervals.length > window) intervals.shift();
      } else intervals = [];
      const machine = regular();
      if (machine) {
        slipUntil = t + slipMs;
        intervals = [];
        st.slips++;
        st.dropped++;
        o.onSlip?.(machine);
        return 'slipping';
      }
      if (tokens < 1) {
        st.dropped++;
        return 'dropped';
      }
      tokens -= 1;
      pending++;
      st.accepted++;
      return 'ok';
    },
    /** Turns accepted since the last call. */
    take(): number {
      const n = pending;
      pending = 0;
      return n;
    },
    slipping(t: number): boolean {
      return t < slipUntil;
    },
    stats(): GovernorStats {
      return { ...st };
    },
  };
}

export type CrankGovernor = ReturnType<typeof createCrankGovernor>;

import type Decimal from 'break_infinity.js';
import type { GameState } from '../engine/state';
import { live } from '../engine/live';
import { avgPerBeat } from '../engine/tuning';
import { logAdd } from '../engine/math';
import { tempo } from '../engine/derived';
import { fmtTime } from './format';

/** Average Lumen per second (log10) from every Hall's live tuning. */
export function rateLog(s: GameState): number {
  const t = tempo(s);
  if (!(t > 0)) return -Infinity;
  let r = -Infinity;
  for (const h of live(s).halls) r = logAdd(r, avgPerBeat(h.c));
  if (s.vigil === 'comet') return -Infinity;
  return r + Math.log10(t);
}

/** "in 1:32" until a cost is affordable, or '' if affordable or unknown. */
export function eta(s: GameState, cost: Decimal, rLog = rateLog(s)): string {
  if (s.lumen.gte(cost) || rLog === -Infinity) return '';
  const need = cost.sub(s.lumen);
  const sec = need.log10() - rLog;
  const t = 10 ** sec;
  return t > 365 * 86400 ? 'a long way off' : `in ${fmtTime(t)}`;
}

export function reducedMotion(s: GameState): boolean {
  if (s.settings.reducedMotion === 'on') return true;
  if (s.settings.reducedMotion === 'off') return false;
  return typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

export function seconds(beats: number, t: number): string {
  if (!(t > 0)) return '';
  return fmtTime(beats / t);
}

/** Screen-reader announcement (ariaNotify where supported, else a polite live region). */
export function announce(text: string): void {
  const d = document as Document & { ariaNotify?: (t: string) => void };
  if (typeof d.ariaNotify === 'function') {
    d.ariaNotify(text);
    return;
  }
  const el = document.getElementById('live-region');
  if (el) {
    el.textContent = '';
    setTimeout(() => (el.textContent = text), 30);
  }
}

export function applySettingsDom(s: GameState): void {
  const root = document.documentElement;
  root.style.setProperty('--scale', String(s.settings.textScale));
  root.classList.toggle('reduce-motion', s.settings.reducedMotion === 'on');
}

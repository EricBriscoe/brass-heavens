import Decimal from 'break_infinity.js';
import type { Notation } from '../engine/state';

let current: Notation = 'scientific';
export function setNotation(n: Notation): void {
  current = n;
}

const NAMES = ['', 'thousand', 'million', 'billion', 'trillion', 'quadrillion', 'quintillion', 'sextillion', 'septillion', 'octillion', 'nonillion', 'decillion'];

function small(x: number): string {
  if (x === 0) return '0';
  const a = Math.abs(x);
  if (a >= 1000) return Math.floor(x).toLocaleString('en-US');
  if (a >= 100) return x.toFixed(0);
  if (a >= 10) return String(Number(x.toFixed(1)));
  return String(Number(x.toFixed(2)));
}

function big(m: number, e: number, notation: Notation): string {
  // m in [1, 10)
  if (notation === 'scientific') {
    let t = m.toFixed(2);
    if (t === '10.00') { t = '1.00'; e++; }
    return `${t}e${e}`;
  }
  const e3 = Math.floor(e / 3) * 3;
  let m3 = m * 10 ** (e - e3);
  let t = m3.toPrecision(3);
  if (Number(t) >= 1000) { m3 /= 1000; t = m3.toPrecision(3); return notation === 'named' && NAMES[(e3 + 3) / 3] ? `${t} ${NAMES[(e3 + 3) / 3]}` : `${t}e${e3 + 3}`; }
  if (notation === 'named') {
    const name = NAMES[e3 / 3];
    return name ? `${t} ${name}` : big(m, e, 'scientific');
  }
  return `${t}e${e3}`;
}

export function fmt(x: Decimal | number, notation: Notation = current): string {
  if (typeof x === 'number') {
    if (Number.isNaN(x)) return '—';
    if (!Number.isFinite(x)) return x > 0 ? '∞' : '-∞';
    if (Math.abs(x) < 1e6) return small(x);
    const e = Math.floor(Math.log10(Math.abs(x)));
    return (x < 0 ? '-' : '') + big(Math.abs(x) / 10 ** e, e, notation);
  }
  if (Number.isNaN(x.mantissa) || Number.isNaN(x.exponent)) return '—';
  if (x.exponent < 6) return fmt(x.toNumber(), notation);
  return (x.mantissa < 0 ? '-' : '') + big(Math.abs(x.mantissa), x.exponent, notation);
}

/** Format a value given as log10. */
export function fmtLog(l: number, notation: Notation = current): string {
  if (l === -Infinity || Number.isNaN(l)) return '0';
  if (l < 6) return small(10 ** l);
  const e = Math.floor(l);
  return big(10 ** (l - e), e, notation);
}

export function fmtTime(sec: number): string {
  if (!Number.isFinite(sec) || sec > 365 * 86400) return 'never';
  sec = Math.max(0, Math.ceil(sec));
  const d = Math.floor(sec / 86400);
  const h = Math.floor((sec % 86400) / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const ss = String(sec % 60).padStart(2, '0');
  if (d) return `${d}d ${h}h`;
  if (h) return `${h}:${String(m).padStart(2, '0')}:${ss}`;
  return `${m}:${ss}`;
}

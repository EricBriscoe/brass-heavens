import { describe, it, expect } from 'vitest';
import Decimal from 'break_infinity.js';
import { fmt, fmtTime, fmtLog } from '../src/app/format';

describe('format', () => {
  it('small numbers', () => {
    expect(fmt(0)).toBe('0');
    expect(fmt(7.25)).toBe('7.25');
    expect(fmt(1234)).toBe('1,234');
    expect(fmt(999999)).toBe('999,999');
  });
  it('large numbers in each notation', () => {
    expect(fmt(1.5e6)).toBe('1.50e6');
    expect(fmt(new Decimal('1e400'))).toBe('1.00e400');
    expect(fmt(1.5e7, 'engineering')).toBe('15.0e6');
    expect(fmt(1.5e7, 'named')).toBe('15.0 million');
    expect(fmt(new Decimal('2e400'), 'named')).toBe('2.00e400');
  });
  it('never prints NaN or Infinity', () => {
    expect(fmt(NaN)).toBe('—');
    expect(fmt(Infinity)).toBe('∞');
    expect(fmtLog(-Infinity)).toBe('0');
  });
  it('fmtLog formats a log10 value', () => {
    expect(fmtLog(9.5)).toBe('3.16e9');
  });
  it('time', () => {
    expect(fmtTime(5)).toBe('0:05');
    expect(fmtTime(3725)).toBe('1:02:05');
    expect(fmtTime(Infinity)).toBe('never');
    expect(fmtTime(86400 * 400)).toBe('never');
  });
});

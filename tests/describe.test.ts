import { describe as group, it, expect } from 'vitest';
import { describe } from '../src/admin/describe';

group('admin log lines from untrusted records', () => {
  it('do not throw on null or oddly shaped data', () => {
    expect(() => describe('act', 'null')).not.toThrow();
    expect(() => describe('ev', '7')).not.toThrow();
    expect(() => describe('act', JSON.stringify({ c: 'applyPeriods', h: 0, periods: 5 }))).not.toThrow();
  });
});

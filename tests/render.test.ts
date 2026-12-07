import { describe, it, expect } from 'vitest';
import { ratioPath } from '../src/render/rosette';
import { pitchFor } from '../src/audio/audio';

describe('rosette icons', () => {
  it('draws one segment per sample, and different ratios draw different figures', () => {
    const p = ratioPath(3, 2, 48);
    expect(p.startsWith('M')).toBe(true);
    expect((p.match(/M/g) ?? []).length).toBe(36);
    expect(ratioPath(5, 4, 48)).not.toBe(p);
  });
});

describe('pitch', () => {
  it('puts the slowest sphere on A2 and keeps period ratios as just intervals', () => {
    expect(pitchFor(12, 12)).toBe(110);
    expect(pitchFor(8, 12) / pitchFor(12, 12)).toBeCloseTo(1.5);
  });
  it('folds anything above 3 kHz down by octaves', () => {
    const f = pitchFor(1, 720);
    expect(f).toBeLessThanOrEqual(3000);
    expect(Math.log2((110 * 720) / f) % 1).toBeCloseTo(0);
  });
});
